package app.parcel.mail

import android.content.BroadcastReceiver
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.PersistableBundle

/** Puts a text where it can be pasted from. */
object Clipboard {
  /** Newer versions of Android show by themselves that something was copied. */
  val told = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU

  /** With [secret] Android leaves the text out of what it shows then. Older versions do not know the mark. */
  fun put(context: Context, text: String, secret: Boolean) {
    val clip = ClipData.newPlainText("Parcel", text)
    if (secret) {
      clip.description.extras = PersistableBundle().apply { putBoolean("android.content.extra.IS_SENSITIVE", true) }
    }
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
  }
}

/** The button for the code of a mail in its notification. It works without opening Parcel. */
class CopyCode : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val code = intent.getStringExtra(CODE) ?: return
    Clipboard.put(context, code, secret = true)
    Notifications.done(context, intent.getLongExtra(MAIL, 0))
  }

  companion object {
    const val CODE = "code"
    const val MAIL = "mail"
  }
}
