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
/// the engine in `native/src/ios.rs`.
class PhonePlugin: Plugin, UNUserNotificationCenterDelegate, QLPreviewControllerDataSource {
  private var webview: WKWebView?
  private var tapped: Int?
  private var writing = false
  private var words: [String: String] = [:]
  private var preview: URL?
  private var askedNotifications = false
  private var keyboard: CGFloat = 0
  private var edgeListeners = false

  @objc public override func load(webview: WKWebView) {
    self.webview = webview
    UNUserNotificationCenter.current().delegate = self
    CatchUp.register(plugin: self)
    observeEdges()
    observeNotes()
    tellEdges()
  }

  // For the interface

  @objc public func edges(_ invoke: Invoke) {
    invoke.resolve(edgeValues())
  }

  @objc public func bars(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(BarsArgs.self)
    DispatchQueue.main.async {
      let style: UIUserInterfaceStyle = args.theme == "light" ? .light : args.theme == "dark" ? .dark : .unspecified
      self.manager.viewController?.overrideUserInterfaceStyle = style
      self.manager.viewController?.view.window?.overrideUserInterfaceStyle = style
      self.webview?.overrideUserInterfaceStyle = style
    }
    invoke.resolve()
  }

  @objc public func ready(_ invoke: Invoke) {
    invoke.resolve()
  }

  @objc public func words(_ invoke: Invoke) throws {
    words = try invoke.parseArgs(WordsArgs.self).asDictionary()
    invoke.resolve()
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
    let mail = tapped
    tapped = nil
    invoke.resolve(Tapped(mail: mail))
  }

  @objc public func writing(_ invoke: Invoke) {
    let answer = writing
    writing = false
    invoke.resolve(["write": answer])
  }

  @objc public func allowed(_ invoke: Invoke) {
    UNUserNotificationCenter.current().getNotificationSettings { settings in
      invoke.resolve(self.allowedValues(settings))
    }
  }

  @objc public func askNotifications(_ invoke: Invoke) {
    askedNotifications = true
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

  @objc public func plan(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(PlanArgs.self)
    CatchUp.schedule(wakeAt: args.wakeAt)
    invoke.resolve()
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

  @objc public func save(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(FileArgs.self)
    DispatchQueue.main.async {
      self.share(URL(fileURLWithPath: args.path), name: args.name, invoke: invoke)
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
      guard let host = invoke.presentingViewController() ?? self.manager.viewController else {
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
      self.share(URL(fileURLWithPath: args.path), name: nil, invoke: invoke, started: true)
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

  /// Runs what waited while Parcel was closed. The engine starts with the window, so this only asks it to catch up
  /// by bringing the process forward long enough for the first sync.
  func catchUp(done: @escaping (Bool) -> Void) {
    DispatchQueue.main.asyncAfter(deadline: .now() + 20) { done(true) }
  }

  private func share(_ url: URL, name: String?, invoke: Invoke, started: Bool = false) {
    guard FileManager.default.fileExists(atPath: url.path) else {
      invoke.reject("the file is gone")
      return
    }
    var item = url
    if let name, name != url.lastPathComponent {
      let named = url.deletingLastPathComponent().appendingPathComponent(name)
      try? FileManager.default.removeItem(at: named)
      try? FileManager.default.copyItem(at: url, to: named)
      item = named
    }
    let sheet = UIActivityViewController(activityItems: [item], applicationActivities: nil)
    guard let host = invoke.presentingViewController() ?? manager.viewController else {
      invoke.reject("no window")
      return
    }
    if let popover = sheet.popoverPresentationController {
      popover.sourceView = host.view
      popover.sourceRect = CGRect(x: host.view.bounds.midX, y: host.view.bounds.midY, width: 0, height: 0)
    }
    host.present(sheet, animated: true)
    if started { invoke.resolve(["started": true]) } else { invoke.resolve() }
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

  private func observeEdges() {
    guard !edgeListeners else { return }
    edgeListeners = true
    let center = NotificationCenter.default
    center.addObserver(forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main) { note in
      self.keyboard = Self.keyboardHeight(note)
      self.tellEdges()
    }
    center.addObserver(forName: UIResponder.keyboardWillHideNotification, object: nil, queue: .main) { _ in
      self.keyboard = 0
      self.tellEdges()
    }
    center.addObserver(forName: UIDevice.orientationDidChangeNotification, object: nil, queue: .main) { _ in
      self.tellEdges()
    }
  }

  private func observeNotes() {
    NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) {
      _ in
      self.tellEdges()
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

  private static func keyboardHeight(_ note: Notification) -> CGFloat {
    guard let frame = note.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return 0 }
    let window = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first?.windows.first
    let converted = window?.convert(frame, from: nil) ?? frame
    let height = (window?.bounds.maxY ?? UIScreen.main.bounds.maxY) - converted.minY
    return max(0, height)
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

private struct FileArgs: Decodable {
  let path: String
  let name: String
}

private struct PlanArgs: Decodable {
  let wakeAt: Int64?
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

private enum CatchUp {
  static func register(plugin: PhonePlugin) {
    BGTaskScheduler.shared.register(forTaskWithIdentifier: catchUpId, using: nil) { task in
      handle(task, plugin: plugin)
    }
    BGTaskScheduler.shared.register(forTaskWithIdentifier: plannedId, using: nil) { task in
      handle(task, plugin: plugin)
    }
    schedule(wakeAt: nil)
  }

  static func schedule(wakeAt: Int64?) {
    let refresh = BGAppRefreshTaskRequest(identifier: catchUpId)
    refresh.earliestBeginDate = Date(timeIntervalSinceNow: 15 * 60)
    try? BGTaskScheduler.shared.submit(refresh)
    guard let wakeAt else { return }
    let planned = BGProcessingTaskRequest(identifier: plannedId)
    planned.requiresNetworkConnectivity = true
    planned.earliestBeginDate = Date(timeIntervalSince1970: TimeInterval(wakeAt) / 1000)
    try? BGTaskScheduler.shared.submit(planned)
  }

  private static func handle(_ task: BGTask, plugin: PhonePlugin) {
    schedule(wakeAt: nil)
    task.expirationHandler = { task.setTaskCompleted(success: false) }
    plugin.catchUp { ok in task.setTaskCompleted(success: ok) }
  }
}
