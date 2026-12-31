package app.parcel.mail

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import java.io.File

/**
 * Installs a new version of Parcel that the engine fetched and checked, see `native/src/update.rs`. Android shows
 * its own question first, and it only accepts a version that is signed with the same key as this one.
 */
object Updates {
  /**
   * Hands the file to the installer of Android. Answers false when Parcel is not allowed to install apps yet: then
   * Android's page for that opens, and the person comes back and tries again.
   */
  fun install(activity: Activity, file: File): Boolean {
    if (!activity.packageManager.canRequestPackageInstalls()) {
      val page = Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:${activity.packageName}"))
      activity.startActivity(page)
      return false
    }
    val installer = activity.packageManager.packageInstaller
    val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL).apply {
      setAppPackageName(activity.packageName)
      if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
        setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
      }
    }
    val id = installer.createSession(params)
    installer.openSession(id).use { session ->
      session.openWrite("parcel.apk", 0, file.length()).use { output ->
        file.inputStream().use { it.copyTo(output) }
        session.fsync(output)
      }
      // Android fills in the outcome, so the intent has to stay changeable.
      val flags = PendingIntent.FLAG_UPDATE_CURRENT or
        (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0)
      val answer = Intent(activity, UpdateAnswer::class.java).setPackage(activity.packageName)
      session.commit(PendingIntent.getBroadcast(activity, id, answer, flags).intentSender)
    }
    return true
  }
}

/** Android says how the installation went. When it wants the person to agree first, its question opens. */
class UpdateAnswer : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    when (val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)) {
      PackageInstaller.STATUS_PENDING_USER_ACTION -> {
        @Suppress("DEPRECATION")
        val question = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
          intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java)
        } else {
          intent.getParcelableExtra(Intent.EXTRA_INTENT)
        }
        question?.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)?.let(context::startActivity)
      }
      PackageInstaller.STATUS_SUCCESS -> Log.i("Parcel", "the new version is installed")
      else -> Log.w("Parcel", "the new version was not installed: $status ${intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)}")
    }
  }
}
