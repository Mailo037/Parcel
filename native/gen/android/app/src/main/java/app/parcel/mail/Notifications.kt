package app.parcel.mail

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.SharedPreferences
import android.net.Uri
import android.os.Build
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.content.edit
import java.util.UUID
import org.json.JSONArray
import org.json.JSONObject

/** What Kotlin has to remember while the interface is not there. */
fun notes(context: Context): SharedPreferences = context.getSharedPreferences("phone", Context.MODE_PRIVATE)

const val WORDS = "words"

/** A text in the language of the person, as the interface left it here. English before its first start. */
fun word(context: Context, key: String, english: String): String =
  JSONObject(notes(context).getString(WORDS, null) ?: "{}").optString(key, english)

/** New mail. Every mailbox has its own channel, so the person can mute it or give it a sound in Android. */
object Notifications {
  /** More would bury everything else. The group still says that there is new mail. */
  private const val MOST_PER_MAILBOX = 8

  /** Android 10 shows 25 for each app and then drops the newest without a word. All mailboxes share these. */
  private const val MOST = 16
  private const val MAIL = "mail:"
  private const val GROUP = "mailbox:"
  private const val STAMP = "stamp"
  private const val WRITE = "write"

  private fun manager(context: Context) = context.getSystemService(NotificationManager::class.java)

  /** `on`, `off`, or `ask` as long as Android still shows its question. */
  fun allowed(activity: MainActivity): String = when {
    manager(activity).areNotificationsEnabled() -> "on"
    Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU -> "off"
    !notes(activity).getBoolean("asked", false) -> "ask"
    activity.shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS) -> "ask"
    else -> "off"
  }

  fun asked(context: Context) = notes(context).edit { putBoolean("asked", true) }

  /** One channel for each mailbox. The channel of a removed mailbox disappears. */
  fun channels(context: Context, mailboxes: JSONArray) {
    val manager = manager(context)
    val wanted = mailboxes.objects().associate { it.getString("id") to it.getString("name") }
    for (channel in manager.notificationChannels) {
      if (channel.id !in wanted) manager.deleteNotificationChannel(channel.id)
    }
    manager.createNotificationChannels(
      wanted.map { (id, name) -> NotificationChannel(id, name.ifBlank { id }, NotificationManager.IMPORTANCE_DEFAULT) }
    )
  }

  /**
   * Mail that this process has announced already, or that arrived while the person was looking. Window and background
   * can report the same one. A new process needs no memory, because the engine reports every mail only once. Snoozed
   * mail is news again when it comes back, and then it has another date.
   */
  private val told = HashSet<Pair<Long, Long>>()

  /** [news] is a list of `News` from `native/src/android.rs`. */
  @Synchronized
  fun show(context: Context, news: JSONArray) {
    // Whoever is looking at Parcel sees new mail in the list.
    val quiet = MainActivity.inUse || !manager(context).areNotificationsEnabled()
    for (mailbox in news.objects()) {
      val fresh = mailbox.getJSONArray("mails").objects().filter { told.add(it.getLong("id") to it.getLong("date")) }
      if (fresh.isEmpty()) continue
      Log.i("Parcel", if (quiet) "new mail without a notification" else "new mail with a notification")
      if (!quiet) show(context, mailbox, fresh)
    }
  }

  private fun show(context: Context, news: JSONObject, fresh: List<JSONObject>) {
    val manager = manager(context)
    val channel = news.getString("account")
    val most = (MOST / manager.notificationChannels.size.coerceAtLeast(1) - 1).coerceIn(1, MOST_PER_MAILBOX)
    val old = manager.activeNotifications.filter { it.notification.channelId == channel && it.tag.orEmpty().startsWith(MAIL) }
    val mails = fresh.take(most)
    old.sortedByDescending { it.notification.`when` }.drop(most - mails.size).forEach { manager.cancel(it.tag, it.id) }

    val hidden = builder(context, channel).setContentTitle(word(context, "newMail", "New mail")).build()
    fun build(change: NotificationCompat.Builder.() -> Unit): Notification = builder(context, channel)
      .setGroup(GROUP + channel)
      .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_SUMMARY)
      .setSubText(news.getString("mailbox"))
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      .setPublicVersion(hidden)
      .apply(change)
      .build()

    // The oldest first, so that the newest ends up on top.
    for (mail in mails.reversed()) {
      val id = mail.getLong("id")
      val subject = mail.getString("subject")
      val snippet = mail.getString("snippet")
      val code = mail.optString("code")
      val notification = build {
        setContentTitle(mail.getString("from"))
        setContentText(listOf(code, subject.ifBlank { snippet }).filter { it.isNotBlank() }.joinToString(" · "))
        setStyle(NotificationCompat.BigTextStyle().bigText("$subject\n$snippet".trim()))
        setWhen(mail.getLong("date"))
        setShowWhen(true)
        setContentIntent(open(context, id))
        if (code.isNotBlank()) {
          addAction(0, word(context, "copyCode", "Copy {code}").replace("{code}", code), copy(context, id, code))
          // Some phones would add the same button once more.
          setAllowSystemGeneratedContextualActions(false)
        }
      }
      manager.notify(MAIL + id, 0, notification)
    }
    // Android draws this one only as the head of the group. It is also the one that makes the sound.
    manager.notify(GROUP + channel, 0, build {
      setGroupSummary(true)
      setContentTitle(mails.first().getString("from"))
      setContentText(mails.first().getString("subject"))
      setContentIntent(open(context, null))
    })
  }

  private fun builder(context: Context, channel: String) = NotificationCompat.Builder(context, channel)
    .setSmallIcon(R.drawable.ic_notification)
    .setColor(context.getColor(R.color.blue))
    .setCategory(NotificationCompat.CATEGORY_EMAIL)
    .setAutoCancel(true)

  /** Parcel is open, so nothing has to point to new mail any more. */
  fun clear(context: Context) = manager(context).cancelAll()

  /** The notification of this mail did its job. */
  fun done(context: Context, mail: Long) {
    val manager = manager(context)
    val shown = manager.activeNotifications
    val channel = shown.find { it.tag == MAIL + mail }?.notification?.channelId ?: return
    manager.cancel(MAIL + mail, 0)
    // Android keeps the head of the group, even with nothing left below it.
    val others = shown.any { it.notification.channelId == channel && it.tag.orEmpty().startsWith(MAIL) && it.tag != MAIL + mail }
    if (!others) manager.cancel(GROUP + channel, 0)
  }

  private fun copy(context: Context, mail: Long, code: String): PendingIntent {
    val intent = Intent(context, CopyCode::class.java)
      .setData(Uri.fromParts("parcel", "copy/$mail", null))
      .putExtra(CopyCode.MAIL, mail)
      .putExtra(CopyCode.CODE, code)
    return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  /** Opens Parcel, at a mail when there is one. Notifications and widgets use it. */
  fun open(context: Context, mail: Long?): PendingIntent {
    val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_VIEW).putExtra(STAMP, stamp(context))
    if (mail != null) intent.data = Uri.fromParts("parcel", "mail/$mail", null)
    return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  /** Opens Parcel with a new mail. Any app may ask for that, it shows nothing that was not there. */
  fun write(context: Context): PendingIntent {
    val intent = Intent(context, MainActivity::class.java)
      .setAction(Intent.ACTION_VIEW)
      .setData(Uri.fromParts("parcel", WRITE, null))
    return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  /** The button of a widget that writes a new mail was tapped. */
  fun writes(intent: Intent): Boolean =
    intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0 &&
      intent.data?.scheme == "parcel" && intent.data?.schemeSpecificPart == WRITE

  /** Every app can start the window of Parcel. Only the notifications of Parcel know this and can open a mail. */
  private fun stamp(context: Context): String = notes(context).getString(STAMP, null)
    ?: UUID.randomUUID().toString().also { notes(context).edit { putString(STAMP, it) } }

  /** The mail that belongs to a tapped notification. */
  fun mailOf(context: Context, intent: Intent): Long? {
    if (intent.getStringExtra(STAMP) != stamp(context)) return null
    // Opened again from the list of recent apps, long after the tap.
    if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return null
    return intent.data?.takeIf { it.scheme == "parcel" }?.schemeSpecificPart?.removePrefix("mail/")?.toLongOrNull()
  }
}

fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }
