package app.parcel.mail

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.os.Bundle
import android.text.format.DateUtils
import android.view.View
import android.widget.RemoteViews
import androidx.core.content.edit
import org.json.JSONObject

/**
 * The widget on the home screen: how much unread mail is in the inbox of all mailboxes, the newest of it, and a
 * button to write. The person makes it as large as they like. With the height of one row it only shows the head.
 */
class InboxWidget : AppWidgetProvider() {
  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = Widgets.draw(context, manager, ids)

  override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
    Widgets.draw(context, manager, intArrayOf(id))
}

/**
 * The engine says what the widgets show, see `Glance` in `native/src/android.rs`: the window after every change in
 * the inbox, `CatchUp` after every run in the background. It is noted here, because Android draws widgets also when
 * Parcel does not run.
 */
object Widgets {
  private const val GLANCE = "glance"
  private const val HEAD_DP = 56
  private const val ROW_DP = 52
  private const val MOST_ROWS = 6

  /** When the launcher does not say how high the widget is. */
  private const val SOME_ROWS = 2

  /** [glance] is `Glance` from `native/src/android.rs`. */
  fun keep(context: Context, glance: JSONObject) {
    notes(context).edit { putString(GLANCE, glance.toString()) }
    draw(context)
  }

  /** Every widget again, for example in another language. */
  fun draw(context: Context) {
    val manager = AppWidgetManager.getInstance(context) ?: return
    draw(context, manager, manager.getAppWidgetIds(ComponentName(context, InboxWidget::class.java)))
  }

  fun draw(context: Context, manager: AppWidgetManager, ids: IntArray) {
    if (ids.isEmpty()) return
    val glance = notes(context).getString(GLANCE, null)?.let(::JSONObject)
    for (id in ids) manager.updateAppWidget(id, inbox(context, glance, room(manager, id)))
  }

  /** How many mails fit. The smallest height is the one in landscape, where the widget is wide and flat. */
  private fun room(manager: AppWidgetManager, id: Int): Int {
    val height = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 0)
    if (height == 0) return SOME_ROWS
    return ((height - HEAD_DP) / ROW_DP).coerceIn(0, MOST_ROWS)
  }

  private fun inbox(context: Context, glance: JSONObject?, room: Int) =
    RemoteViews(context.packageName, R.layout.widget_inbox).apply {
      val unread = glance?.optInt("unread") ?: 0
      val mails = glance?.optJSONArray("mails")?.objects().orEmpty().take(room)
      setTextViewText(R.id.title, word(context, "inbox", "Inbox"))
      setOnClickPendingIntent(R.id.head, Notifications.open(context, null))
      setContentDescription(R.id.write, word(context, "write", "Write"))
      setOnClickPendingIntent(R.id.write, Notifications.write(context))
      setTextViewText(R.id.count, unread.toString())
      setViewVisibility(R.id.count, if (unread > 0) View.VISIBLE else View.GONE)
      // Before the first start of Parcel there is nothing to say yet.
      setTextViewText(R.id.empty, word(context, "allRead", "Everything is read"))
      setViewVisibility(R.id.empty, if (glance != null && room > 0 && mails.isEmpty()) View.VISIBLE else View.GONE)
      removeAllViews(R.id.rows)
      for (mail in mails) addView(R.id.rows, row(context, mail))
    }

  private fun row(context: Context, mail: JSONObject) = RemoteViews(context.packageName, R.layout.widget_mail).apply {
    setTextViewText(R.id.from, mail.getString("from"))
    setTextViewText(R.id.subject, mail.getString("subject").ifBlank { mail.getString("snippet") })
    setTextViewText(R.id.date, date(context, mail.getLong("date")))
    setOnClickPendingIntent(R.id.mail, Notifications.open(context, mail.getLong("id")))
  }

  /** The time for mail of today, otherwise the day. In the format of the phone. */
  private fun date(context: Context, at: Long): String {
    val flags = if (DateUtils.isToday(at)) {
      DateUtils.FORMAT_SHOW_TIME
    } else {
      DateUtils.FORMAT_SHOW_DATE or DateUtils.FORMAT_ABBREV_MONTH
    }
    return DateUtils.formatDateTime(context, at, flags)
  }
}
