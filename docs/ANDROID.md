# The Android app

The interface and the mail engine are the same as everywhere. This page is about the part around them.

| Where                                                                         | What                                                                    |
| ----------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `native/src/android.rs`                                                       | The Rust half: one engine for the window and for runs in the background |
| `native/gen/android/app/src/main/java/app/parcel/mail`                        | The Kotlin half                                                         |
| `ui/src/lib/api/android.ts`                                                   | What the interface can ask of the phone, as `host().phone`              |
| `ui/src/shell/device.svelte.ts` and `back.svelte.ts`, `ui/src/features/phone` | Back button and bars, notifications, taps from widgets, the settings    |
| `native/tauri.android.conf.json`, `native/capabilities/mobile.json`           | Settings and permissions of Tauri for Android                           |

`tauri android init` made `native/gen/android`. The files belong to this repository and are changed by hand. Do not run it again.

## Passwords

`VaultKey.kt` makes a random key for the vault of the engine and stores it in a file that only a key from the Android Keystore can open. That second key never leaves the Keystore. It also works while the phone is locked, because mail has to arrive then too. If that key is lost for good, Parcel starts with an empty vault and every mailbox asks for its password again. If the Keystore only does not answer, Parcel asks the person to try again and keeps everything. Backups of Android leave everything out.

## While Parcel is closed

Android stops the app soon after the person leaves it. There is no server of Parcel that could wake it, so it looks by itself:

- `CatchUp.kt` runs about every 15 minutes, the shortest time Android allows. It starts the engine without a window and calls `Engine::catch_up`, which fetches new mail, sends what is due and brings snoozed mail back.
- For planned and snoozed mail an alarm wakes Parcel in between, at `Engine::wake_at`. It rings on the minute when the person allows "Alarms and reminders". Otherwise Android may let it wait for up to an hour. The settings of Parcel show a button for it, and so does the question when a mail should go out.
- Before Android 12, planned and snoozed mail waits for the next time the phone wakes up when it has been lying still for long.
- Both need a network. Without one they wait until it is back, or until the person opens Parcel, which brings snoozed mail back at once.
- A phone that is used rarely, or a maker that saves battery harder, can make both later.

`ndk_context`, plugins and everything else from Tauri do not exist in such a run. A feature that works in `catch_up` must not need them.

## Notifications

Each mailbox has its own channel, so the person can choose its sound or mute it in Android. The lock screen shows only "New mail" when the phone hides private content. A tap opens the mail. There are none while Parcel is in front.

A mail with a code gets a button that copies it without opening Parcel (`CopyCode` in `Clipboard.kt`). Such a copy is marked as sensitive, so that Android leaves the code out of its preview.

## The widget

`Widgets.kt` draws the widget "Inbox" for the home screen: the number of unread mails in the inbox of all mailboxes, the newest of them, and a pen that writes a new mail. A tap on a mail opens it like its notification does. How many mails it shows depends on its height. Flat as one cell, it only shows its head.

The engine says what it shows (`Glance` in `native/src/android.rs`): the window after every change in the inbox, `catch_up` after every run in the background. Kotlin notes it, because Android draws widgets while Parcel is closed. The texts come from `words` and are drawn again when the language changes. The colours in `res/values` and `res/values-night` are those of `tokens.css`.

## Touch

`feel` in `PhonePlugin.kt` gives every touch from `$lib/feel` to `performHapticFeedback`, with the newer kinds of Android 14 where they exist. So the setting of Android for touch feedback counts as well as the switch of Parcel, and no permission is needed. `navigator.vibrate` does nothing in the WebView.

## Servers at home

From Android 17 on, the person has to agree before an app may reach a server in the home network. `host().phone?.allowServers(hosts)` asks when one of the servers is there, and does nothing for all others. The sheet that connects a mailbox calls it.

## New versions

The engine fetches the APK of a new release into the folder `updates` beside the database and checks its size, its checksum and the signature of the release. `install` in `PhonePlugin.kt` hands it to the installer of Android in `Updates.kt`, which asks the person and reports back to `UpdateAnswer`. The first time, Android wants Parcel to be allowed to install apps (`REQUEST_INSTALL_PACKAGES`): its page for that opens, and the person taps Install again.

Android installs a new version only over one with the same key. The released app is signed in `release.yml` with the key from the secrets, see [BUILD.md](../BUILD.md). The debug app has another key, so it cannot update to a release: remove it once and install the released app.

## Bars and the keyboard

The page lies behind the status bar and the navigation bar. Use `--edge-top`, `--edge-right`, `--edge-bottom` and `--edge-left` from `tokens.css` for the room they need, not `env(safe-area-inset-*)`, because older versions of the WebView get those wrong. The keyboard makes the page smaller, and `--edge-bottom` is 0 as long as it is open.

The symbols in the status bar are light on the phone, because the head is blue. A page with a light top sets `screen.lightTop` while it is open.

## Trying it

`node scripts/phone.mjs <apk>` **removes an installed Parcel with all its data**, installs the debug app on the phone or emulator that `adb` sees, tries everything on this page and takes pictures. With Dovecot 2.3 on the computer (`dovecot-core` and `dovecot-imapd` on Ubuntu 24.04), it also connects a mailbox and sends mail to it while Parcel is open, in the background and closed. Closing it for real takes root, which an emulator without the apps of Google gives. The job `Android` on GitHub does all of this and keeps the app for download. When Android refuses to install a newer debug app over an older one, remove the old one first, because the two have different keys.
