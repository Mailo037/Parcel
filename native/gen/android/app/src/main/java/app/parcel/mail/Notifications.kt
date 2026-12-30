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
import androidx.core.app.NotificationCompat
import androidx.core.content.edit
import org.json.JSONArray
import org.json.JSONObject

/** What Kotlin has to remember while the interface is not there. */
fun notes(context: Context): SharedPreferences = context.getSharedPreferences("phone", Context.MODE_PRIVATE)

/** New mail. Every mailbox has its own channel, so the person can mute it or give it a sound in Android. */
object Notifications {
  /** More would bury everything else. The group still says that there is new mail. */
  private const val MOST_PER_MAILBOX = 8
  private const val MAIL = "mail:"
  private const val GROUP = "mailbox:"

  private fun manager(context: Context) = context.getSystemService(NotificationManager::class.java)

  fun words(context: Context, newMail: String) = notes(context).edit { putString("new_mail", newMail) }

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

  /** [news] is a list of `News` from `native/src/android.rs`. Window and background may report the same mail. */
  @Synchronized
  fun show(context: Context, news: JSONArray) {
    // Whoever is looking at Parcel sees new mail in the list.
    if (MainActivity.visible || !manager(context).areNotificationsEnabled()) return
    for (mailbox in news.objects()) show(context, mailbox)
  }

  private fun show(context: Context, news: JSONObject) {
    val manager = manager(context)
    val channel = news.getString("account")
    val there = manager.activeNotifications.map { it.tag }.toSet()
    val mails = news.getJSONArray("mails").objects().take(MOST_PER_MAILBOX).filter { MAIL + it.getLong("id") !in there }
    if (mails.isEmpty()) return

    val hidden = builder(context, channel).setContentTitle(notes(context).getString("new_mail", "New mail")).build()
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
      val notification = build {
        setContentTitle(mail.getString("from"))
        setContentText(subject.ifBlank { snippet })
        setStyle(NotificationCompat.BigTextStyle().bigText("$subject\n$snippet".trim()))
        setWhen(mail.getLong("date"))
        setShowWhen(true)
        setContentIntent(open(context, id))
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

  private fun open(context: Context, mail: Long?): PendingIntent {
    val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_VIEW)
    if (mail != null) intent.data = Uri.fromParts("parcel", "mail/$mail", null)
    return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
  }

  /** The mail that belongs to a tapped notification. */
  fun mailOf(intent: Intent): Long? {
    // Opened again from the list of recent apps, long after the tap.
    if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) return null
    return intent.data?.takeIf { it.scheme == "parcel" }?.schemeSpecificPart?.removePrefix("mail/")?.toLongOrNull()
  }
}

fun JSONArray.objects(): List<JSONObject> = List(length()) { getJSONObject(it) }
