package app.parcel.mail

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.util.Log
import androidx.core.content.edit
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.util.concurrent.TimeUnit
import org.json.JSONObject

/**
 * Fetches new mail, sends planned mail and brings snoozed mail back while nobody looks at Parcel.
 *
 * Android runs it about every fifteen minutes, which is the shortest time it allows. An alarm wakes Parcel for
 * planned and snoozed mail in between.
 */
class CatchUp(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
  override fun doWork(): Result {
    // An open Parcel does all of this itself, and a mail that can still be undone must not go out early.
    if (MainActivity.open) return Result.success()
    if (!VaultKey.unlock(applicationContext, window = false)) return later()
    val answer = Native.catchUp()
    if (answer.isEmpty()) {
      Log.w("Parcel", "the engine did not start in the background")
      return later()
    }
    val report = JSONObject(answer)
    val plan = report.optJSONObject("plan")
    if (plan != null && !followed) {
      Notifications.channels(applicationContext, plan.getJSONArray("mailboxes"))
      remember(applicationContext, plan)
      wake(applicationContext)
    }
    Notifications.show(applicationContext, report.getJSONArray("news"))
    report.optJSONObject("glance")?.let { Widgets.keep(applicationContext, it) }
    return if (report.getBoolean("again")) later() else Result.success()
  }

  /** A mailbox with a wrong password fails every time, so there is an end to trying. */
  private fun later(): Result = if (runAttemptCount < 2) Result.retry() else Result.success()

  companion object {
    private const val ROUTINE = "routine"
    private const val NOW = "now"
    private const val WAKE_AT = "wake_at"
    private const val A_MOMENT = 60_000L

    /** There is a window, and it sends every new plan itself. The process ends together with it. */
    @Volatile
    private var followed = false

    private val online = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()

    /** Called while Parcel is open: [plan] is `Plan` from `native/src/android.rs`. */
    fun plan(context: Context, plan: JSONObject) {
      followed = true
      val mailboxes = plan.getJSONArray("mailboxes")
      Notifications.channels(context, mailboxes)
      remember(context, plan)
      val work = WorkManager.getInstance(context)
      if (mailboxes.length() == 0) {
        work.cancelUniqueWork(ROUTINE)
      } else {
        val routine = PeriodicWorkRequestBuilder<CatchUp>(15, TimeUnit.MINUTES).setConstraints(online).build()
        work.enqueueUniquePeriodicWork(ROUTINE, ExistingPeriodicWorkPolicy.UPDATE, routine)
      }
      wake(context)
    }

    private fun remember(context: Context, plan: JSONObject) = notes(context).edit {
      if (plan.isNull(WAKE_AT)) remove(WAKE_AT) else putLong(WAKE_AT, plan.getLong(WAKE_AT))
    }

    /** The person has left Parcel. Android may stop it soon, so whatever is about to happen happens now. */
    fun left(context: Context) {
      val at = notes(context).getLong(WAKE_AT, Long.MAX_VALUE)
      wake(context)
      // A run that waits already does the same work.
      if (at < System.currentTimeMillis() + A_MOMENT) now(context, ExistingWorkPolicy.KEEP)
    }

    /** Behind a run that is busy, because that one may have looked at what is due already. */
    fun now(context: Context, policy: ExistingWorkPolicy = ExistingWorkPolicy.APPEND_OR_REPLACE) {
      val request = OneTimeWorkRequestBuilder<CatchUp>().setConstraints(online)
      // Before Android 12 this would need a notification of its own.
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        request.setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
      }
      WorkManager.getInstance(context).enqueueUniqueWork(NOW, policy, request.build())
    }

    /** Android wakes Parcel on the minute. Otherwise it can take up to an hour while the phone sleeps. */
    fun onTime(context: Context): Boolean =
      Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms(context).canScheduleExactAlarms()

    private fun alarms(context: Context) = context.getSystemService(AlarmManager::class.java)

    /** Sets the alarm for the next planned or snoozed mail. When its time is over, the next routine run cares for it. */
    private fun wake(context: Context) {
      val at = notes(context).getLong(WAKE_AT, 0)
      val alarm = PendingIntent.getBroadcast(
        context, 0, Intent(context, Alarm::class.java), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
      )
      when {
        at <= System.currentTimeMillis() -> alarms(context).cancel(alarm)
        onTime(context) -> alarms(context).setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm)
        else -> alarms(context).setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, alarm)
      }
    }
  }
}

/** A planned mail has to go out, or a snoozed one comes back. */
class Alarm : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    CatchUp.now(context)
  }
}
