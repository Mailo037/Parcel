import AuthenticationServices
import BackgroundTasks
import Foundation
import QuickLook
import SwiftRs
import Tauri
import UIKit
import UserNotifications
import WebKit

private let catchUpId = "app.parcel.mail.catchup"
private let plannedId = "app.parcel.mail.planned"
private let copyCode = "copy-code"

/// What the interface and the engine can ask of the phone. The interface calls it in `ui/src/lib/api/android.ts`,
/// the engine in `native/src/ios.rs` and `phone.rs`. Tauri calls commands on a queue of its own, so everything that
/// touches the window or the fields of this class goes to the main queue first.
class PhonePlugin: Plugin, UNUserNotificationCenterDelegate, QLPreviewControllerDataSource {
  private var webview: WKWebView?
  private var tapped: Int?
  private var words: [String: String] = [:]
  private var preview: URL?
  private var askedNotifications = false
  private var keyboard: CGFloat = 0
  private var page: ASWebAuthenticationSession?
  /// Wakes the engine for a run in the background, once it runs.
  private var engine: Channel?
  /// Who waits for the end of that run.
  private var waiting: [(Bool) -> Void] = []
  /// When the engine has something to do next.
  private var wakeAt: Date?

  @objc public override func load(webview: WKWebView) {
    self.webview = webview
    // The page leaves room for the edges itself. With the room of iOS on top, it would end above the lower edge.
    webview.scrollView.contentInsetAdjustmentBehavior = .never
    // Both have to happen before the app has finished launching. Tauri makes the window in time for that.
    UNUserNotificationCenter.current().delegate = self
    CatchUp.register(plugin: self)
    observe()
    tellEdges()
  }

  // For the interface

  @objc public func edges(_ invoke: Invoke) {
    DispatchQueue.main.async { invoke.resolve(self.edgeValues()) }
  }

  @objc public func bars(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BarsArgs.self)
    DispatchQueue.main.async {
      let style: UIUserInterfaceStyle = args.theme == "light" ? .light : args.theme == "dark" ? .dark : .unspecified
      self.manager.viewController?.overrideUserInterfaceStyle = style
      self.manager.viewController?.view.window?.overrideUserInterfaceStyle = style
      self.webview?.overrideUserInterfaceStyle = style
      // The head of Parcel is blue on a phone, also in the light theme. The window belongs to Tauri, so Info.plist
      // leaves the status bar to the app instead of the view controller.
      UIApplication.shared.setStatusBarStyle(args.darkTop ? .darkContent : .lightContent, animated: true)
    }
    invoke.resolve()
  }

  @objc public func ready(_ invoke: Invoke) {
    invoke.resolve()
  }

  @objc public func words(_ invoke: Invoke) throws {
    let words = try invoke.parseArgs(WordsArgs.self).asDictionary()
    DispatchQueue.main.async { self.words = words }
    invoke.resolve()
  }

  /// Opens the sign-in page of a provider above Parcel. In Safari, iOS would suspend Parcel, and nobody would be there
  /// when the page comes back to the address of this phone. The engine hears the answer itself, so the address that
  /// ends the page here is never used. Somebody who closes the page can open it again, as with a browser.
  @objc public func signIn(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(SignInArgs.self)
    guard let url = URL(string: args.url), url.scheme == "https" else {
      invoke.reject("no sign-in page")
      return
    }
    DispatchQueue.main.async {
      self.page?.cancel()
      let session = ASWebAuthenticationSession(url: url, callbackURLScheme: "app.parcel.mail") { _, _ in }
      session.presentationContextProvider = self
      guard session.start() else {
        invoke.reject("the sign-in page does not open")
        return
      }
      self.page = session
      invoke.resolve()
    }
  }

  @objc public func copy(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(CopyArgs.self)
    if args.secret {
      UIPasteboard.general.setItems(
        [["public.utf8-plain-text": args.text]],
        options: [.expirationDate: Date().addingTimeInterval(60), .localOnly: true]
      )
    } else {
      UIPasteboard.general.string = args.text
    }
    invoke.resolve(["told": false])
  }

  @objc public func feel(_ invoke: Invoke) throws {
    let kind = try invoke.parseArgs(FeelArgs.self).kind
    DispatchQueue.main.async { Feel.play(kind) }
    invoke.resolve()
  }

  @objc public func tapped(_ invoke: Invoke) {
    DispatchQueue.main.async {
      let mail = self.tapped
      self.tapped = nil
      invoke.resolve(Tapped(mail: mail))
    }
  }

  /// There is no widget on iOS that could ask for a new mail.
  @objc public func writing(_ invoke: Invoke) {
    invoke.resolve(["write": false])
  }

  @objc public func allowed(_ invoke: Invoke) {
    UNUserNotificationCenter.current().getNotificationSettings { settings in
      DispatchQueue.main.async { invoke.resolve(self.allowedValues(settings)) }
    }
  }

  @objc public func askNotifications(_ invoke: Invoke) {
    DispatchQueue.main.async { self.askedNotifications = true }
    UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound, .badge]) { _, _ in
      self.allowed(invoke)
    }
  }

  @objc public func allowServers(_ invoke: Invoke) {
    invoke.resolve()
  }

  @objc public func openSettings(_ invoke: Invoke) {
    DispatchQueue.main.async {
      if let url = URL(string: UIApplication.openSettingsURLString) {
        UIApplication.shared.open(url)
      }
    }
    invoke.resolve()
  }

  // For the engine

  /// The engine is there and can be woken through `channel`. A task that started Parcel waits for that.
  @objc public func background(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BackgroundArgs.self)
    DispatchQueue.main.async {
      self.engine = args.channel
      if !self.waiting.isEmpty { self.wake() }
    }
    invoke.resolve()
  }

  /// The run in the background is over, and its notifications are out.
  @objc public func caughtUp(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(CaughtUpArgs.self)
    DispatchQueue.main.async {
      let waiting = self.waiting
      self.waiting = []
      waiting.forEach { $0(args.ok) }
    }
    invoke.resolve()
  }

  /// A sign-in came to its end, so its page can go.
  @objc public func signedIn(_ invoke: Invoke) {
    DispatchQueue.main.async {
      self.page?.cancel()
      self.page = nil
    }
    invoke.resolve()
  }

  @objc public func plan(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PlanArgs.self)
    DispatchQueue.main.async {
      self.wakeAt = args.wakeAt.map { Date(timeIntervalSince1970: TimeInterval($0) / 1000) }
      CatchUp.schedule(wakeAt: self.wakeAt)
      invoke.resolve()
    }
  }

  @objc public func glance(_ invoke: Invoke) {
    invoke.resolve()
  }

  @objc public func notify(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(NotifyArgs.self)
    DispatchQueue.main.async {
      if UIApplication.shared.applicationState == .active {
        invoke.resolve()
        return
      }
      Notifications.show(args.news, words: self.words)
      invoke.resolve()
    }
  }

  /// Answers when the sheet is closed, because the engine deletes the file after that.
  @objc public func save(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PathArgs.self)
    DispatchQueue.main.async {
      self.share(URL(fileURLWithPath: args.path), invoke: invoke) { saved in invoke.resolve(["saved": saved]) }
    }
  }

  @objc public func open(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PathArgs.self)
    let url = URL(fileURLWithPath: args.path)
    guard FileManager.default.fileExists(atPath: url.path) else {
      invoke.reject("no_app")
      return
    }
    DispatchQueue.main.async {
      self.preview = url
      let preview = QLPreviewController()
      preview.dataSource = self
      guard let host = self.top() else {
        invoke.reject("no_app")
        return
      }
      host.present(preview, animated: true)
      invoke.resolve()
    }
  }

  @objc public func install(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PathArgs.self)
    DispatchQueue.main.async {
      if self.share(URL(fileURLWithPath: args.path), invoke: invoke) { invoke.resolve(["started": true]) }
    }
  }

  func numberOfPreviewItems(in controller: QLPreviewController) -> Int { preview == nil ? 0 : 1 }

  func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem {
    (preview ?? URL(fileURLWithPath: "/")) as QLPreviewItem
  }

  func userNotificationCenter(
    _ center: UNUserNotificationCenter, willPresent notification: UNNotification,
    withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void
  ) {
    completionHandler([])
  }

  func userNotificationCenter(
    _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
    withCompletionHandler completionHandler: @escaping () -> Void
  ) {
    let info = response.notification.request.content.userInfo
    if response.actionIdentifier == copyCode, let code = info["code"] as? String {
      UIPasteboard.general.setItems(
        [["public.utf8-plain-text": code]],
        options: [.expirationDate: Date().addingTimeInterval(60), .localOnly: true]
      )
      if let mail = info["mail"] as? Int { trigger("copied", data: ["mail": mail] as JSObject) }
    } else if let mail = info["mail"] as? Int {
      tapped = mail
      trigger("tapped", data: [:] as JSObject)
    }
    completionHandler()
  }

  /// Lets the engine do what waited while Parcel was closed. `done` hears when it is over.
  fileprivate func catchUp(done: @escaping (Bool) -> Void) {
    waiting.append(done)
    if waiting.count == 1 { wake() }
  }

  private func wake() {
    engine?.send(["wake": true] as JsonObject)
  }

  fileprivate func planAgain() {
    CatchUp.schedule(wakeAt: wakeAt)
  }

  /// A mail that can still be undone has to go out although the person leaves right after "Send".
  private func leave() {
    guard let wakeAt, wakeAt.timeIntervalSinceNow < 20 else { return }
    var task = UIBackgroundTaskIdentifier.invalid
    let end = {
      guard task != .invalid else { return }
      UIApplication.shared.endBackgroundTask(task)
      task = .invalid
    }
    task = UIApplication.shared.beginBackgroundTask(expirationHandler: end)
    catchUp { _ in end() }
  }

  /// Shows the share sheet. `closed` hears whether the person did something with the file.
  @discardableResult
  private func share(_ file: URL, invoke: Invoke, closed: @escaping (Bool) -> Void = { _ in }) -> Bool {
    guard FileManager.default.fileExists(atPath: file.path) else {
      invoke.reject("the file is gone")
      return false
    }
    guard let host = top() else {
      invoke.reject("no window")
      return false
    }
    let sheet = UIActivityViewController(activityItems: [file], applicationActivities: nil)
    var told = false
    let tell = { (saved: Bool) in
      if !told { closed(saved) }
      told = true
    }
    sheet.completionWithItemsHandler = { [weak sheet] activity, completed, _, _ in
      if completed || activity == nil { return tell(completed) }
      // Somebody left one of the apps in the sheet. The sheet may still be there for another one.
      DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
        if sheet?.presentingViewController == nil { tell(false) }
      }
    }
    // On an iPad the sheet is a bubble and needs a place to point at.
    if let popover = sheet.popoverPresentationController {
      popover.sourceView = host.view
      popover.sourceRect = CGRect(x: host.view.bounds.midX, y: host.view.bounds.midY, width: 0, height: 0)
      popover.permittedArrowDirections = []
    }
    host.present(sheet, animated: true)
    return true
  }

  /// What lies on top of Parcel. iOS shows nothing above a controller that shows something already.
  private func top() -> UIViewController? {
    var controller = manager.viewController
    while let above = controller?.presentedViewController, !above.isBeingDismissed { controller = above }
    return controller
  }

  private func allowedValues(_ settings: UNNotificationSettings) -> Allowed {
    let notifications: String
    switch settings.authorizationStatus {
    case .authorized, .provisional, .ephemeral: notifications = "on"
    case .denied: notifications = "off"
    default: notifications = askedNotifications ? "off" : "ask"
    }
    return Allowed(notifications: notifications, onTime: true)
  }

  private func observe() {
    let center = NotificationCenter.default
    center.addObserver(forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main) { note in
      self.makeRoom(note)
    }
    center.addObserver(forName: UIResponder.keyboardWillHideNotification, object: nil, queue: .main) { note in
      self.makeRoom(note, hidden: true)
    }
    center.addObserver(forName: UIDevice.orientationDidChangeNotification, object: nil, queue: .main) { _ in
      // The new edges are there once the window has turned.
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { self.tellEdges() }
    }
    center.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
      self.tellEdges()
    }
    center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in
      self.leave()
    }
  }

  /// The keyboard makes the page smaller, as on Android. Otherwise it would lie above the lower part of it.
  /// One that floats on an iPad takes no room.
  private func makeRoom(_ note: Notification, hidden: Bool = false) {
    guard let webview, let host = webview.superview, let window = host.window else { return }
    var covered: CGFloat = 0
    if !hidden, let frame = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect {
      let place = host.convert(frame, from: window.screen.coordinateSpace)
      if place.maxY >= host.bounds.maxY - 1 { covered = max(0, host.bounds.maxY - place.minY) }
    }
    keyboard = covered
    tellEdges()
    host.backgroundColor = webview.backgroundColor
    let time = note.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double ?? 0.25
    UIView.animate(withDuration: time) {
      webview.frame = CGRect(x: 0, y: 0, width: host.bounds.width, height: host.bounds.height - covered)
      // iOS may have moved the page to show the field. There is room for it now.
      webview.scrollView.contentOffset = .zero
    }
  }

  private func tellEdges() {
    trigger("edges", data: edgeValues())
  }

  private func edgeValues() -> JSObject {
    let insets = manager.viewController?.view.safeAreaInsets ?? webview?.safeAreaInsets ?? .zero
    let bottom = keyboard > 0 ? 0 : Double(insets.bottom)
    return [
      "top": Double(insets.top),
      "right": Double(insets.right),
      "bottom": bottom,
      "left": Double(insets.left),
    ]
  }
}

extension PhonePlugin: ASWebAuthenticationPresentationContextProviding {
  func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
    webview?.window ?? ASPresentationAnchor()
  }
}

@_cdecl("init_plugin_phone")
public func initPluginPhone() -> Plugin {
  PhonePlugin()
}

// Arguments

private struct Allowed: Encodable {
  let notifications: String
  let onTime: Bool
}

private struct Tapped: Encodable {
  let mail: Int?
}

private struct BarsArgs: Decodable {
  let darkTop: Bool
  let darkBottom: Bool
  let theme: String
}

private struct CopyArgs: Decodable {
  let text: String
  let secret: Bool
}

private struct FeelArgs: Decodable {
  let kind: String
}

private struct PathArgs: Decodable {
  let path: String
}

private struct SignInArgs: Decodable {
  let url: String
}

private struct BackgroundArgs: Decodable {
  let channel: Channel
}

private struct CaughtUpArgs: Decodable {
  let ok: Bool
}

private struct PlanArgs: Decodable {
  /// Milliseconds since 1970.
  let wakeAt: Int64?
  enum CodingKeys: String, CodingKey { case wakeAt = "wake_at" }
}

private struct WordsArgs: Decodable {
  let newMail: String?
  let copyCode: String?
  let copied: String?
  func asDictionary() -> [String: String] {
    var words: [String: String] = [:]
    if let newMail { words["newMail"] = newMail }
    if let copyCode { words["copyCode"] = copyCode }
    if let copied { words["copied"] = copied }
    return words
  }
}

private struct NotifyArgs: Decodable {
  let news: [News]
}

private struct News: Decodable {
  let mailbox: String
  let mails: [Headline]
}

private struct Headline: Decodable {
  let id: Int
  let from: String
  let subject: String
  let snippet: String
  let code: String?
}

private enum Feel {
  static func play(_ kind: String) {
    switch kind {
    case "tap", "release":
      UIImpactFeedbackGenerator(style: .light).impactOccurred()
    case "tick":
      UISelectionFeedbackGenerator().selectionChanged()
    case "snap", "on", "off":
      UIImpactFeedbackGenerator(style: .medium).impactOccurred()
    case "hold":
      UIImpactFeedbackGenerator(style: .heavy).impactOccurred()
    case "done":
      UINotificationFeedbackGenerator().notificationOccurred(.success)
    case "wrong":
      UINotificationFeedbackGenerator().notificationOccurred(.error)
    default:
      break
    }
  }
}

private enum Notifications {
  static func show(_ news: [News], words: [String: String]) {
    let center = UNUserNotificationCenter.current()
    let copy = UNNotificationAction(identifier: copyCode, title: words["copyCode"]?.replacingOccurrences(of: "{code}", with: "") ?? "Copy", options: [])
    center.setNotificationCategories([UNNotificationCategory(identifier: "code", actions: [copy], intentIdentifiers: [])])
    for box in news {
      for mail in box.mails {
        let content = UNMutableNotificationContent()
        content.title = mail.from
        content.subtitle = box.mailbox
        content.body = mail.subject.isEmpty ? mail.snippet : mail.subject
        content.sound = .default
        content.userInfo = ["mail": mail.id]
        if let code = mail.code {
          content.body = "\(code) · \(content.body)"
          content.categoryIdentifier = "code"
          content.userInfo["code"] = code
        }
        let request = UNNotificationRequest(identifier: "mail-\(mail.id)", content: content, trigger: nil)
        center.add(request)
      }
    }
  }
}

/// Runs in the background. iOS decides when they happen, the dates here are only the earliest ones.
private enum CatchUp {
  static func register(plugin: PhonePlugin) {
    for id in [catchUpId, plannedId] {
      BGTaskScheduler.shared.register(forTaskWithIdentifier: id, using: .main) { task in handle(task, plugin: plugin) }
    }
  }

  /// A new request takes the place of the old one.
  static func schedule(wakeAt: Date?) {
    let refresh = BGAppRefreshTaskRequest(identifier: catchUpId)
    let soon = Date(timeIntervalSinceNow: 15 * 60)
    refresh.earliestBeginDate = wakeAt.map { min($0, soon) } ?? soon
    try? BGTaskScheduler.shared.submit(refresh)
    guard let wakeAt else {
      BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: plannedId)
      return
    }
    let planned = BGProcessingTaskRequest(identifier: plannedId)
    planned.requiresNetworkConnectivity = true
    planned.earliestBeginDate = wakeAt
    try? BGTaskScheduler.shared.submit(planned)
  }

  private static func handle(_ task: BGTask, plugin: PhonePlugin) {
    // Each request counts only once.
    plugin.planAgain()
    var open = true
    let end = { (ok: Bool) in
      if open { task.setTaskCompleted(success: ok) }
      open = false
    }
    // The engine may go on with the rest the next time.
    task.expirationHandler = { DispatchQueue.main.async { end(false) } }
    plugin.catchUp(done: end)
  }
}
