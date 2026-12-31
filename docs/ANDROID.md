# The Android app

The interface and the mail engine are the same as everywhere. This page is about the part around them.

| Where                                                                         | What                                                                    |
| ----------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `native/src/android.rs`                                                       | The Rust half: one engine for the window and for runs in the background |
| `native/gen/android/app/src/main/java/app/parcel/mail`                        | The Kotlin half                                                         |
| `ui/src/lib/api/android.ts`                                                   | What the interface can ask of the phone, as `host().phone`              |
| `ui/src/shell/device.svelte.ts` and `back.svelte.ts`, `ui/src/features/phone` | Back button and bars, notifications and their rows in the settings      |
| `native/tauri.android.conf.json`, `native/capabilities/mobile.json`           | Settings and permissions of Tauri for Android                           |

`tauri android init` made `native/gen/android`. The files belong to this repository and are changed by hand. Do not run it again.

## Passwords

`VaultKey.kt` makes a random key for the vault of the engine and stores it in a file that only a key from the Android Keystore can open. That second key never leaves the Keystore. It also works while the phone is locked, because mail has to arrive then too. If that key is lost for good, Parcel starts with an empty vault and every mailbox asks for its password again. If the Keystore only does not answer, Parcel asks the person to try again and keeps everything. Backups of Android leave everything out.

## While Parcel is closed

Android stops the app soon after the person leaves it. There is no server of Parcel that could wake it, so it looks by itself:

- `CatchUp.kt` runs about every 15 minutes, the shortest time Android allows. It starts the engine without a window and calls `Engine::catch_up`, which fetches new mail and sends what is due.
- For planned mail an alarm wakes Parcel in between, at `Engine::wake_at`. It rings on the minute when the person allows "Alarms and reminders". Otherwise Android may let it wait for up to an hour. The settings of Parcel show a button for it, and so does the question when a mail should go out.
- Before Android 12, planned mail waits for the next time the phone wakes up when it has been lying still for long.
- A phone that is used rarely, or a maker that saves battery harder, can make both later.

`ndk_context`, plugins and everything else from Tauri do not exist in such a run. A feature that works in `catch_up` must not need them.

## Notifications

Each mailbox has its own channel, so the person can choose its sound or mute it in Android. The lock screen shows only "New mail" when the phone hides private content. A tap opens the mail. There are none while Parcel is in front.

A mail with a code gets a button that copies it without opening Parcel (`CopyCode` in `Clipboard.kt`). Such a copy is marked as sensitive, so that Android leaves the code out of its preview.

## Servers at home

From Android 17 on, the person has to agree before an app may reach a server in the home network. `host().phone?.allowServers(hosts)` asks when one of the servers is there, and does nothing for all others. The sheet that connects a mailbox calls it.

## Bars and the keyboard

The page lies behind the status bar and the navigation bar. Use `--edge-top`, `--edge-right`, `--edge-bottom` and `--edge-left` from `tokens.css` for the room they need, not `env(safe-area-inset-*)`, because older versions of the WebView get those wrong. The keyboard makes the page smaller, and `--edge-bottom` is 0 as long as it is open.

The symbols in the status bar are light on the phone, because the head is blue. A page with a light top sets `screen.lightTop` while it is open.

## Trying it

`node scripts/phone.mjs <apk>` **removes an installed Parcel with all its data**, installs the debug app on the phone or emulator that `adb` sees, tries everything on this page and takes pictures. With Dovecot 2.3 on the computer (`dovecot-core` and `dovecot-imapd` on Ubuntu 24.04), it also connects a mailbox and sends mail to it while Parcel is open, in the background and closed. Closing it for real takes root, which an emulator without the apps of Google gives. The job `Android` on GitHub does all of this and keeps the app for download. When Android refuses to install a newer debug app over an older one, remove the old one first, because the two have different keys.
