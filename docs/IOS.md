# The iOS app

One app for iPhone and iPad. The interface and the mail engine are the same as everywhere. This page is about the part around them, and about installing the app without the App Store.

| Where                                                           | What                                                              |
| --------------------------------------------------------------- | ----------------------------------------------------------------- |
| `native/src/ios.rs`                                             | The Rust half: files, sign-in pages, runs in the background       |
| `native/src/phone.rs`                                           | What it shares with Android: notifications, when to wake, updates |
| `native/ios`                                                    | The Swift half                                                    |
| `ui/src/lib/api/android.ts`                                     | What the interface can ask of the phone, as `host().phone`        |
| `native/tauri.ios.conf.json`, `native/capabilities/mobile.json` | Settings and permissions of Tauri for iOS                         |

`tauri ios init` made `native/gen/apple`. The files belong to this repository and are changed by hand. Do not run it again.

## Sideloading

Apple does not let an app from outside the App Store install itself. A release therefore carries an unsigned IPA, `Parcel_<version>.ipa`. You sign it with your own Apple ID when you install it.

1. Download the IPA from the [latest release](https://github.com/Mailo037/Parcel/releases/latest), or the debug IPA from Actions, iOS, `parcel-debug-ipa`.
2. Install it with [AltStore](https://altstore.io), [SideStore](https://sidestore.io), [Sideloadly](https://sideloadly.io) or another sideload tool, signed in with your Apple ID.
3. On the iPhone or iPad, trust that Apple ID under Settings, General, VPN & Device Management, if iOS asks.

A free Apple ID keeps a sideloaded app for seven days. After that the same tool signs it again. A paid Apple Developer account lasts a year. The mail, the mailboxes and the settings stay when you install a newer IPA over the old one, as long as the bundle identifier stays `app.parcel.mail`.

Parcel looks for a new IPA by itself. "Install" opens the share sheet with that file, and the sideload tool takes it from there.

## Passwords

The key of the vault lies in the Keychain of iOS, readable after the first unlock, so that mail can arrive while the phone is locked. If the Keychain does not answer, Parcel says so and keeps everything.

An app that was signed without the entitlements for the Keychain, as some sideload tools and the simulator do it, gets no answer from it at all. On such a first start the key goes into the file `vault.key` beside the vault and stays there. Both lie in the folder of Parcel that no other app can read, but together in a backup of the device. So prefer a tool that signs with your Apple ID.

## While Parcel is closed

iOS decides when a closed app may run. Parcel asks for a run about every fifteen minutes, and earlier when planned or snoozed mail needs it. There is no promise for a time, and a phone that is used rarely gets few runs. So the question when a mail should go out says that Parcel has to run at that time. Somebody who swipes Parcel away in the app switcher gets no runs at all until they open it again. Opening Parcel always catches up.

`CatchUp` in `PhonePlugin.swift` asks for the runs. When one comes, it wakes `follow` in `native/src/ios.rs` through a channel. That calls `Engine::catch_up`, which fetches new mail, sends what is due and brings snoozed mail back, and says `caughtUp` when the notifications are out. If iOS had ended Parcel, it starts it for the run, and the run waits for the engine.

When the person leaves right after "Send", Parcel asks iOS for the seconds it takes until the mail is gone.

## Sign-in pages

Google and Microsoft come back to an address on this phone, where the engine listens. In Safari that would fail, because iOS suspends Parcel behind it. `host().openSignIn` therefore shows the page above Parcel with `ASWebAuthenticationSession`, and it closes when the engine has its answer.

## Notifications

A tap opens the mail. A mail with a code gets a button that copies it. There are none while Parcel is in front. iOS asks once whether Parcel may notify.

## The phone around it

The page lies behind the status bar and the home indicator. Below a width of 760 it is the one of a phone, above that the one of a computer. So an iPad shows list and mail side by side, with larger text, rows and buttons than on a computer (`data-touch`), and in a small Split View it looks like an iPhone. `--edge-top`, `--edge-right`, `--edge-bottom` and `--edge-left` are the room they need. iOS adds no room of its own (`contentInsetAdjustmentBehavior`). The keyboard makes the page smaller (`makeRoom`), and `--edge-bottom` is 0 as long as it is open. One that floats on an iPad changes nothing.

Every touch answers with the haptics of iOS. Saving a file opens the share sheet, and the file is deleted from the cache of Parcel when it closes. A PDF opens in the viewer of iOS.

Proton Mail cannot be connected on a phone, because Proton Mail Bridge runs only on a computer.

## Trying it

The job `iOS` on GitHub builds the IPA, starts the app on a simulated iPhone and iPad and keeps pictures of both as `simulator-pictures`. It fails when the mail engine did not start. Runs in the background, sign-in pages and the sideload tools need a real device. Runs can be asked for in the debugger of Xcode while Parcel is paused:

```
e -l objc -- (void)[[BGTaskScheduler sharedScheduler] _simulateLaunchForTaskWithIdentifier:@"app.parcel.mail.catchup"]
```
