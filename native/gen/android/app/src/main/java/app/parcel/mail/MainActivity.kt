package app.parcel.mail

import android.content.Intent
import android.content.res.Configuration
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.view.ViewTreeObserver
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AlertDialog
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type
import java.io.IOException
import kotlin.concurrent.thread

/** The window of Parcel. What it shows is in `ui`. */
class MainActivity : TauriActivity() {
  companion object {
    /** The person looks at Parcel right now, so new mail needs no notification. */
    @Volatile
    var inUse = false
      private set

    /** The window is there and does everything itself, so nothing has to run in the background. */
    @Volatile
    var open = false
      private set

    /** The interface draws within a second. If it never does, an empty window is better than an endless icon. */
    private const val LONGEST_SPLASH = 5_000L
  }

  /** How far bars and camera holes reach into the window, in pixels. */
  var edges: Insets = Insets.NONE
    private set
  var onEdges = {}

  /** The interface has drawn itself. Until then Android shows the icon. */
  var ready = false

  private var page: WebView? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    unlock()
    // Android restores a window with the intent that once started it. That tap is long over.
    if (savedInstanceState != null) intent = Intent(this, MainActivity::class.java)
    enableEdgeToEdge()
    window.isNavigationBarContrastEnforced = false
    super.onCreate(savedInstanceState)

    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets -> fit(view, insets) }
    val start = SystemClock.uptimeMillis()
    content.viewTreeObserver.addOnPreDrawListener(object : ViewTreeObserver.OnPreDrawListener {
      override fun onPreDraw(): Boolean {
        val done = ready || SystemClock.uptimeMillis() - start > LONGEST_SPLASH
        if (done) content.viewTreeObserver.removeOnPreDrawListener(this) else content.postInvalidateDelayed(16)
        return done
      }
    })
  }

  /** The engine waits for the key of the vault. The window does not, so that Android never sees it hang. */
  private fun unlock(startOver: Boolean = false) {
    val app = applicationContext
    thread {
      val done = try {
        VaultKey.unlock(app, window = true, startOver)
      } catch (error: IOException) {
        Log.w("Parcel", "no key for the vault", error)
        false
      }
      if (!done) runOnUiThread { askAboutKey() }
    }
  }

  /** The Keystore may only be busy, so the person decides whether the passwords are given up. */
  private fun askAboutKey() {
    if (isFinishing || isDestroyed) return
    ready = true
    AlertDialog.Builder(this)
      .setTitle(word(this, "lockedTitle", "Parcel cannot reach your passwords"))
      .setMessage(word(this, "lockedText", "The secure storage of this phone does not answer."))
      .setPositiveButton(word(this, "tryAgain", "Try again")) { _, _ -> unlock() }
      .setNegativeButton(word(this, "startOver", "Forget the passwords")) { _, _ -> unlock(startOver = true) }
      .setCancelable(false)
      .show()
  }

  /** A tap can wake Parcel before the plugin exists. The plugin then looks at the intent of the window. */
  override fun onNewIntent(intent: Intent) {
    setIntent(intent)
    super.onNewIntent(intent)
  }

  /** Back behaves like Home. The process would end otherwise, and a window that is opened again at once with it. */
  override fun finishAfterTransition() {
    if (!moveTaskToBack(true)) super.finishAfterTransition()
  }

  /**
   * The page lies behind the bars and learns how far they reach, because what `env(safe-area-inset-*)` says
   * depends on the version of the WebView. The keyboard makes the page smaller.
   */
  private fun fit(content: View, insets: WindowInsetsCompat): WindowInsetsCompat {
    val bars = Type.systemBars() or Type.displayCutout()
    val covered = insets.getInsets(bars)
    val keyboard = insets.getInsets(Type.ime()).bottom
    content.setPadding(0, 0, 0, keyboard)
    edges = Insets.of(covered.left, covered.top, covered.right, if (keyboard > 0) 0 else covered.bottom)
    onEdges()
    return WindowInsetsCompat.Builder(insets).setInsets(bars, Insets.NONE).setInsets(Type.ime(), Insets.NONE).build()
  }

  override fun onWebViewCreate(webView: WebView) {
    page = webView
    webView.setBackgroundColor(getColor(R.color.ground))
  }

  override fun onStart() {
    super.onStart()
    open = true
  }

  override fun onResume() {
    super.onResume()
    inUse = true
    Notifications.clear(this)
  }

  /** The person goes away. `onStop` can come seconds later, and mail that arrives until then would go unnoticed. */
  override fun onPause() {
    inUse = false
    super.onPause()
  }

  override fun onStop() {
    open = false
    super.onStop()
    CatchUp.left(this)
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    // The WebView only looks at the text size of the phone when it is created.
    page?.settings?.textZoom = (newConfig.fontScale * 100).toInt()
  }
}
