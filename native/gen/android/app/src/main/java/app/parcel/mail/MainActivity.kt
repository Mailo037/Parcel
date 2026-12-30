package app.parcel.mail

import android.content.res.Configuration
import android.os.Bundle
import android.os.SystemClock
import android.view.View
import android.view.ViewTreeObserver
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type
import kotlin.concurrent.thread

/** The window of Parcel. What it shows is in `ui`. */
class MainActivity : TauriActivity() {
  companion object {
    /** The person can see Parcel right now. */
    @Volatile
    var visible = false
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
    val app = applicationContext
    thread { VaultKey.unlock(app, window = true) }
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
    visible = true
    Notifications.clear(this)
  }

  override fun onStop() {
    visible = false
    super.onStop()
    CatchUp.left(this)
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    // The WebView only looks at the text size of the phone when it is created.
    page?.settings?.textZoom = (newConfig.fontScale * 100).toInt()
  }
}
