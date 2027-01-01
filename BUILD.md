# Building Parcel

## What you need

- Node 24.15 or newer, or 22.22.2 or a newer 22
- Rust 1.98 or newer
- For the Windows app: the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (WebView2 is part of Windows 11)
- For the apps for macOS and Linux: see [docs/DESKTOP.md](docs/DESKTOP.md#building)
- For the Android app: JDK 17 or newer, the Android SDK with platform 37, and NDK 28 or newer
- For the iOS app: a Mac with Xcode, the iOS targets of Rust, XcodeGen and CocoaPods. See [The iOS app](#the-ios-app)

```
npm install
```

## Running

| Command                                        | What it does                                                                               |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `npm run demo`                                 | The interface with sample mail in the browser, no engine needed. See [The demo](#the-demo) |
| `npm run tauri dev`                            | The native app                                                                             |
| `cargo run -p parcel-server` and `npm run dev` | The website with a real engine, at http://127.0.0.1:5173                                   |

The native app is built from `native`. The website is `npm run build` plus `cargo build --release -p parcel-server`.

### The Android app

Set `ANDROID_HOME` to the Android SDK and `NDK_HOME` to the NDK. Then `npm run tauri android dev` starts the app on a phone or an emulator, and this builds a version for testing:

```
rustup target add aarch64-linux-android x86_64-linux-android
npm run tauri android build -- --debug --apk --target aarch64
```

The same app is ready for download on GitHub: Actions, Android, the latest run, `parcel-debug-apk`. How it works inside is in [docs/ANDROID.md](docs/ANDROID.md).

### The iOS app

```
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
brew install xcodegen cocoapods
npm run tauri ios dev
```

starts the app on a simulator or a connected iPhone. This builds an IPA for sideloading:

```
npm run tauri ios build -- --debug --target aarch64 --no-sign
```

The same app is ready for download on GitHub: Actions, iOS, the latest run, `parcel-debug-ipa`. How to install it is in [docs/IOS.md](docs/IOS.md).

### The demo

Everything works on sample data and nothing leaves the browser. These words behind the address show other states, together as `?trouble&platform=android` if needed:

| Word                                                     | What it shows                                                              |
| -------------------------------------------------------- | -------------------------------------------------------------------------- |
| `platform=windows`, `macos`, `linux`, `android` or `ios` | The title bar of the app, and what differs there                           |
| `empty`                                                  | The first start without mailboxes                                          |
| `loading`                                                | The first download                                                         |
| `broken`                                                 | A mail engine that did not start                                           |
| `offline`                                                | No connection                                                              |
| `trouble`                                                | A mailbox that needs a new sign-in, and one that gets no new mail          |
| `unregistered`                                           | Outlook in a build without a client ID                                     |
| `code`                                                   | A mail with a code comes in after a moment                                 |
| `update`                                                 | A new version is out, with a `platform` it is fetched and ready to install |
| `login` or `setup`                                       | The pages of the website before the inbox                                  |

A mailbox connects with any password, and the login takes every password with ten characters. These words in the address or the password make something else happen: `wrong`, `apppass` (wants an app password), `noimap`, `noserver`, `nobridge`, `cert` (asks about the certificate), `slow` (takes three seconds). An address at a domain with `unknown` in it finds no servers.

All icons and their movements are at http://127.0.0.1:5173/icons.html, see [docs/ICONS.md](docs/ICONS.md).

### The server

[docs/SERVER.md](docs/SERVER.md) explains how to run the website, with Docker or without, and lists all settings. While you develop, none is needed: `cargo run -p parcel-server` only answers this computer, keeps its data in `data`, and shows the code for the first visit in the console. `cargo run -p parcel-server reset-password` shows a new one.

`deploy` holds the files for Docker. They take the interface and the server from the folder as it is, so nothing has to be built before.

## The Windows app

```
npx tauri build
```

builds the installer into `target/release/bundle/nsis`. It installs for the current user and speaks the language of the system. On Linux the same command with `--target x86_64-pc-windows-gnu` works when `mingw-w64`, `nsis` and that Rust target are installed. That installer is good for a test, releases come from Windows.

The security policy (CSP) only counts in a built app, not in `npm run tauri dev`. So look at a change to frames, pictures or links in the app that `npx tauri build --debug --no-bundle` makes. This also works on Linux, with `libwebkit2gtk-4.1-dev`.

### Sign-in pages of Google and Microsoft

They need client IDs. Parcel reads them from the environment when it starts, or else keeps the ones that were in the environment when it was built. Without them it offers only passwords.

| Variable                      | Meaning                                                                                                                                                                                 |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `PARCEL_GOOGLE_CLIENT_ID`     | Google Cloud, Google Auth Platform, Clients: a client of the type "Desktop app". Read the note below before a release                                                                   |
| `PARCEL_GOOGLE_CLIENT_SECRET` | Belongs to the ID. Google does not treat it as a secret in a desktop app, but asks for it                                                                                               |
| `PARCEL_MICROSOFT_CLIENT_ID`  | Microsoft Entra, App registrations: account types "Any Entra ID Tenant + Personal Microsoft accounts", `http://localhost` for "Mobile and desktop applications", public clients allowed |

Google lets everybody sign in only after it has checked the app. Under "Audience", publish the app and have the scope `https://mail.google.com/` verified. Until then only 100 people can sign in, and while the app is in "Testing", every sign-in ends after seven days. Leave the variable empty as long as that is not done: Gmail then connects with app passwords.

### Where the app keeps things

| What                                                     | Windows                                     |
| -------------------------------------------------------- | ------------------------------------------- |
| Mail (`parcel.db`) and the encrypted passwords (`vault`) | `%LOCALAPPDATA%\app.parcel.mail`            |
| The key of the vault                                     | Credential Manager, `vault.app.parcel.mail` |
| Size and position of the window                          | `%APPDATA%\app.parcel.mail`                 |

A vault whose key is gone is renamed to `vault-<time>.old`, and the mailboxes ask for their passwords again. On Linux the key lies in the Secret Service, or in `vault.key` beside the vault when there is none.

## Checks

| Command                        | What it checks                                                                                                                                   |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `npm run check`                | Types and Svelte warnings                                                                                                                        |
| `npm run lint`                 | Formatting, languages, design rules                                                                                                              |
| `npm test`                     | Tests of the interface                                                                                                                           |
| `npm run shots`                | Takes pictures of the running demo in many sizes and looks, into `shots/`                                                                        |
| `npm run e2e`                  | Uses the real website with a real mail server in a browser. The script says what it needs                                                        |
| `node scripts/phone.mjs <apk>` | Installs the debug app fresh on a connected phone or emulator and tries it, also with a real mail server, see [docs/ANDROID.md](docs/ANDROID.md) |
| `cargo test`                   | Tests of the engine and the server. Also writes the TypeScript types                                                                             |
| `cargo clippy --all-targets`   | Rust warnings                                                                                                                                    |
| `npm run licenses`             | Collects the licenses of all libraries. Needed after new or updated ones                                                                         |

`cargo test` leaves out `native`, because it needs the webview of the system. Use `cargo clippy -p parcel-app --all-targets` and `cargo test -p parcel-app` for it.

On GitHub, `check.yml` runs all of this for every pull request, except `npm run shots`. `windows.yml` tests the app on Windows and attaches the installer to the run, unsigned. `desktop.yml` builds and starts the apps for Linux and macOS.

## Releases

1. Set the new version in `Cargo.toml`, under `[workspace.package]`, in `native/gen/apple/project.yml` and in the `Info.plist` beside it, and with `npm version <version> --no-git-tag-version`. Then run `cargo update --workspace` and `npm run licenses`.
2. Give `CHANGELOG.md` a heading for it, for example `## 1.2.0`, with what is new.
3. Merge that into `main`. `release.yml` builds and signs the app for Windows and Android, builds the files for Linux, macOS and iOS and publishes all of them with the text from the changelog. It does nothing when the version has no text or is released already.

A release takes about ten minutes, plus the builds for iOS and macOS on a Mac. The Android app is built for ARM only, which nearly every phone has, and reuses the Rust of the last release. The Windows installer leaves out the tests, which the push of the same commit runs, and reuses the cache of `main` as long as there is no certificate. The iOS app is unsigned, so that people can sideload it. When only its job fails, the release comes without it: run the failed job again, and the IPA is added.

The apps find a new release by themselves, fetch it and install it after one tap, see `crates/parcel-core/src/features/updates`. They know their files by the endings of the names, `_x64-setup.exe`, `_universal.dmg`, `_amd64.AppImage`, `universal.apk` and `.ipa`, so keep those.

`SHA256SUMS.txt` holds the hashes of all files of a release. `sha256sum -c SHA256SUMS.txt --ignore-missing` checks what was downloaded. Its last line is a signature, and the version is signed with the hashes. The apps install a new version only when the signature fits a key in `crates/parcel-core/src/features/updates/keys.pub` and the file has the signed hash. So somebody who can only change the files of a release brings nothing onto the devices. Parcel 0.3.0 and older do not look at the signature yet. It does not help against somebody who can change `main` or the workflows, because GitHub signs for them too: protect the account with two-factor authentication.

These belong into the settings of the repository, under "Secrets and variables", "Actions":

| Name                                                    | Kind     | Meaning                                       |
| ------------------------------------------------------- | -------- | --------------------------------------------- |
| `WINDOWS_CERTIFICATE`                                   | Secret   | The certificate with its key (PFX), as base64 |
| `WINDOWS_CERTIFICATE_PASSWORD`                          | Secret   | The password of that file                     |
| `PARCEL_GOOGLE_CLIENT_SECRET`                           | Secret   | See above, may be missing                     |
| `PARCEL_GOOGLE_CLIENT_ID`, `PARCEL_MICROSOFT_CLIENT_ID` | Variable | See above, may be missing                     |
| `UPDATE_KEY`                                            | Secret   | The key that signs the updates, see below     |
| `ANDROID_KEYSTORE`                                      | Secret   | The key of the Android app (JKS), as base64   |
| `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_PASSWORD`     | Secret   | The passwords of that file and of the key     |
| `ANDROID_KEY_ALIAS`                                     | Secret   | The name of the key in that file              |

Without the certificate the installer is published unsigned, and Windows warns with SmartScreen before it installs it. Without the Android key a release stops with an error. Certificates sold since June 2023 do not come as a PFX file any more: their key stays on a USB key or in the cloud of the seller. So choose a seller with signing in the cloud, and let `windows.yml` sign with its tool through [`signCommand`](https://v2.tauri.app/distribute/sign/windows/). If you do have a PFX file, `[Convert]::ToBase64String([IO.File]::ReadAllBytes("parcel.pfx"))` in PowerShell turns the file into text.

The Android key is made once and never again: Android installs a new version only over one with the same key, so a lost key means that everybody has to install Parcel afresh. Keep it and its passwords safe outside of GitHub. `keytool -genkeypair -v -keystore parcel.jks -keyalg RSA -keysize 4096 -validity 36500 -alias parcel` makes it (keytool comes with the JDK), and the PowerShell line above turns it into text.

The key of the updates is made once too: `node scripts/sign.mjs key parcel-update.key`, in a folder outside of the repository for the file if you can. The text of that file becomes the secret `UPDATE_KEY`, and the changed `keys.pub` is committed. Until then, a release stops before it builds anything. Keep the file safe outside of GitHub and never commit it: without it, no installed app takes an update any more, and everybody has to install Parcel by hand once. To change the key, run the command again with another file name, so that `keys.pub` has both, release once with the old secret, and only then change the secret and take the old line out.

## Structure

See the table in [AGENTS.md](AGENTS.md).
