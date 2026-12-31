package app.parcel.mail

import android.Manifest
import android.app.Activity
import android.app.UiModeManager
import android.content.ActivityNotFoundException
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.provider.Settings
import android.util.Log
import android.view.HapticFeedbackConstants
import android.webkit.MimeTypeMap
import androidx.core.content.FileProvider
import androidx.core.content.edit
import androidx.core.view.WindowCompat
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.IOException
import java.net.Inet6Address
import java.net.InetAddress
import java.net.UnknownHostException
import kotlin.concurrent.thread

private const val NOTIFICATIONS = "notifications"
private const val LOCAL_NETWORK = "local_network"

/**
 * What the interface and the engine can ask of the phone. The interface calls it in `ui/src/lib/api/android.ts`,
 * the engine in `native/src/android.rs`. Everything here runs on the main thread.
 */
@TauriPlugin(
  permissions = [
    Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = NOTIFICATIONS),
    Permission(strings = [Manifest.permission.ACCESS_LOCAL_NETWORK], alias = LOCAL_NETWORK),
  ]
)
class PhonePlugin(activity: Activity) : Plugin(activity) {
  private val activity = activity as MainActivity

  /** The mail whose notification was tapped, until the interface asks for it. */
  private var tapped: Long? = Notifications.mailOf(activity, activity.intent)

  /** The button of a widget that writes a new mail was tapped, until the interface asks for it. */
  private var writing = Notifications.writes(activity.intent)

  init {
    this.activity.onEdges = { trigger("edges", edges()) }
    CopyCode.onCopied = { mail -> trigger("copied", JSObject().put("mail", mail)) }
  }

  override fun onNewIntent(intent: Intent) {
    if (Notifications.writes(intent)) {
      writing = true
      return trigger("write", JSObject())
    }
    tapped = Notifications.mailOf(activity, intent) ?: return
    trigger("tapped", JSObject())
  }

  // For the interface

  /** How far bars and camera holes reach into the page, in CSS pixels. */
  @Command
  fun edges(invoke: Invoke) = invoke.resolve(edges())

  private fun edges(): JSObject {
    val density = activity.resources.displayMetrics.density.toDouble()
    val edges = activity.edges
    return JSObject()
      .put("top", edges.top / density)
      .put("right", edges.right / density)
      .put("bottom", edges.bottom / density)
      .put("left", edges.left / density)
  }

  /** Dark or light symbols in the bars, and the theme for the start screen of the next time. */
  @Command
  fun bars(invoke: Invoke) {
    val wanted = invoke.getArgs()
    WindowCompat.getInsetsController(activity.window, activity.window.decorView).apply {
      isAppearanceLightStatusBars = wanted.getBoolean("darkTop")
      isAppearanceLightNavigationBars = wanted.getBoolean("darkBottom")
    }
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
      val mode = when (wanted.getString("theme")) {
        "light" -> UiModeManager.MODE_NIGHT_NO
        "dark" -> UiModeManager.MODE_NIGHT_YES
        else -> UiModeManager.MODE_NIGHT_AUTO
      }
      activity.getSystemService(UiModeManager::class.java).setApplicationNightMode(mode)
    }
    invoke.resolve()
  }

  /** The interface has drawn itself. */
  @Command
  fun ready(invoke: Invoke) {
    Log.i("Parcel", "the interface is ready")
    activity.ready = true
    invoke.resolve()
  }

  /** Text for the time when no interface is there that could translate. See [word]. */
  @Command
  fun words(invoke: Invoke) {
    notes(activity).edit { putString(WORDS, invoke.getArgs().toString()) }
    Widgets.draw(activity)
    invoke.resolve()
  }

  /** Copies a text. Answers whether Android tells the person about it. */
  @Command
  fun copy(invoke: Invoke) {
    val wanted = invoke.getArgs()
    Clipboard.put(activity, wanted.getString("text"), wanted.getBoolean("secret"))
    invoke.resolve(JSObject().put("told", Clipboard.told))
  }

  /**
   * A short touch of the phone, chosen by what happened. Android picks the strength, and gives none when the person
   * turned touch feedback off in its settings.
   */
  @Command
  fun feel(invoke: Invoke) {
    val eleven = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
    val modern = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE
    val kind = when (invoke.getArgs().getString("kind")) {
      "tap" -> HapticFeedbackConstants.KEYBOARD_TAP
      "tick" -> if (modern) HapticFeedbackConstants.SEGMENT_FREQUENT_TICK else HapticFeedbackConstants.CLOCK_TICK
      "snap" -> if (modern) HapticFeedbackConstants.GESTURE_THRESHOLD_ACTIVATE else HapticFeedbackConstants.CONTEXT_CLICK
      "release" -> if (modern) HapticFeedbackConstants.GESTURE_THRESHOLD_DEACTIVATE else HapticFeedbackConstants.CLOCK_TICK
      "hold" -> HapticFeedbackConstants.LONG_PRESS
      "on" -> if (modern) HapticFeedbackConstants.TOGGLE_ON else HapticFeedbackConstants.CONTEXT_CLICK
      "off" -> if (modern) HapticFeedbackConstants.TOGGLE_OFF else HapticFeedbackConstants.CLOCK_TICK
      "done" -> if (eleven) HapticFeedbackConstants.CONFIRM else HapticFeedbackConstants.CONTEXT_CLICK
      "wrong" -> if (eleven) HapticFeedbackConstants.REJECT else HapticFeedbackConstants.LONG_PRESS
      else -> null
    }
    if (kind != null) activity.window.decorView.performHapticFeedback(kind)
    invoke.resolve()
  }

  /** The mail whose notification was tapped, only once. */
  @Command
  fun tapped(invoke: Invoke) {
    invoke.resolve(JSObject().put("mail", tapped))
    tapped = null
  }

  /** Whether a widget asked for a new mail, only once. */
  @Command
  fun writing(invoke: Invoke) {
    invoke.resolve(JSObject().put("write", writing))
    writing = false
  }

  /** What Android allows. `ask` means that Parcel may still ask for it. */
  @Command
  fun allowed(invoke: Invoke) = invoke.resolve(
    JSObject().put(NOTIFICATIONS, Notifications.allowed(activity)).put("onTime", CatchUp.onTime(activity))
  )

  @Command
  fun askNotifications(invoke: Invoke) {
    Notifications.asked(activity)
    requestPermissionForAlias(NOTIFICATIONS, invoke, "answered")
  }

  @PermissionCallback
  fun answered(invoke: Invoke) = allowed(invoke)

  /**
   * From Android 17 on, the person has to agree before Parcel may reach a mail server in the home network.
   * Parcel remembers the servers, because the question can become necessary later: at home, or after an update.
   */
  @Command
  fun allowServers(invoke: Invoke) {
    val typed = invoke.getArgs().getJSONArray("hosts")
    val hosts = notes(activity).getStringSet("servers", null).orEmpty() + List(typed.length()) { typed.getString(it) }
    notes(activity).edit { putStringSet("servers", hosts) }
    val permission = Manifest.permission.ACCESS_LOCAL_NETWORK
    if (Build.VERSION.SDK_INT < 37 || activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
      return invoke.resolve()
    }
    thread {
      val home = hosts.any { isAtHome(it) }
      activity.runOnUiThread {
        if (home) requestPermissionForAlias(LOCAL_NETWORK, invoke, "serversAnswered") else invoke.resolve()
      }
    }
  }

  /** If the person said no, the connection fails and says so. */
  @PermissionCallback
  fun serversAnswered(invoke: Invoke) = invoke.resolve()

  private fun isAtHome(host: String): Boolean = try {
    // Everything in the same Wi-Fi counts too, and with IPv6 those can be public addresses.
    val network = activity.getSystemService(ConnectivityManager::class.java)
    val near = network.getLinkProperties(network.activeNetwork)?.routes.orEmpty()
      .filter { !it.hasGateway() && it.destination.prefixLength > 0 }
    InetAddress.getAllByName(host).any { address ->
      val uniqueLocal = address is Inet6Address && address.address[0].toInt() and 0xfe == 0xfc
      address.isSiteLocalAddress || address.isLinkLocalAddress || uniqueLocal || near.any { it.matches(address) }
    }
  } catch (_: UnknownHostException) {
    // The lookup of these names goes through the home network already.
    host.endsWith(".local", ignoreCase = true)
  }

  /** Opens the page of Android where the person can allow something: `notifications` or `on_time`. */
  @Command
  fun openSettings(invoke: Invoke) {
    val app = Uri.fromParts("package", activity.packageName, null)
    val page = when {
      invoke.getArgs().getString("page") == NOTIFICATIONS ->
        Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
      Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> Intent(Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM, app)
      else -> Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, app)
    }
    activity.startActivity(page)
    invoke.resolve()
  }

  // For the engine

  /** The mailboxes, and when Parcel has to wake up next. */
  @Command
  fun plan(invoke: Invoke) {
    CatchUp.plan(activity, invoke.getArgs())
    invoke.resolve()
  }

  /** What the widgets on the home screen show. */
  @Command
  fun glance(invoke: Invoke) {
    Widgets.keep(activity, invoke.getArgs())
    invoke.resolve()
  }

  /**
   * Waits behind everything that Android has said before. A busy Parcel gets the commands of the engine first and
   * does not know yet that the person has left.
   */
  @Command
  fun notify(invoke: Invoke) {
    val news = invoke.getArgs().getJSONArray("news")
    Handler(Looper.getMainLooper()).post {
      Notifications.show(activity, news)
      invoke.resolve()
    }
  }

  /** Installs a new version of Parcel, see [Updates]. */
  @Command
  fun install(invoke: Invoke) {
    val file = File(invoke.getArgs().getString("path"))
    thread {
      try {
        invoke.resolve(JSObject().put("started", Updates.install(activity, file)))
      } catch (error: Exception) {
        invoke.reject(error.message ?: error.javaClass.simpleName)
      }
    }
  }

  /**
   * Opens a PDF from the cache in the app that Android has for PDFs. That app may only read this one file.
   * Without such an app the answer is "no_app", which the engine turns into its own error.
   */
  @Command
  fun open(invoke: Invoke) {
    val file = File(invoke.getArgs().getString("path"))
    try {
      val uri = FileProvider.getUriForFile(activity, "${activity.packageName}.fileprovider", file)
      val intent = Intent(Intent.ACTION_VIEW).apply {
        setDataAndType(uri, "application/pdf")
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }
      activity.startActivity(intent)
      invoke.resolve()
    } catch (error: ActivityNotFoundException) {
      invoke.reject("no_app")
    } catch (error: Exception) {
      invoke.reject(error.message ?: error.javaClass.simpleName)
    }
  }

  /** Copies a file from a mail into the Downloads folder. Android adds a number when the name is taken. */
  @Command
  fun save(invoke: Invoke) {
    val file = File(invoke.getArgs().getString("path"))
    val name = invoke.getArgs().getString("name")
    thread {
      try {
        saveToDownloads(file, name)
        invoke.resolve()
      } catch (error: Exception) {
        invoke.reject(error.message ?: error.javaClass.simpleName)
      }
    }
  }

  private fun saveToDownloads(file: File, name: String) {
    // Not the type that the mail claims: Android would add the ending of a wrong type to the name.
    val type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
    val entry = ContentValues().apply {
      put(MediaStore.Downloads.DISPLAY_NAME, name)
      put(MediaStore.Downloads.MIME_TYPE, type ?: "application/octet-stream")
      put(MediaStore.Downloads.IS_PENDING, 1)
    }
    val resolver = activity.contentResolver
    val folder = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    val target = resolver.insert(folder, entry) ?: throw IOException("no place in Downloads")
    try {
      val stream = resolver.openOutputStream(target) ?: throw IOException("Downloads can not be written")
      stream.use { output -> file.inputStream().use { it.copyTo(output) } }
      resolver.update(target, ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }, null, null)
    } catch (error: Exception) {
      resolver.delete(target, null, null)
      throw error
    }
  }
}
