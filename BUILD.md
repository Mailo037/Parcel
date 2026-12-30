# Building Parcel

## What you need

- Node 22 or newer
- Rust 1.98 or newer
- For the Windows app: the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) (WebView2 is part of Windows 11)
- For the Android app: JDK 17 or newer, the Android SDK with platform 37, and NDK 28 or newer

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

### The demo

Everything works on sample data and nothing leaves the browser. These words behind the address show other states, together as `?trouble&platform=android` if needed:

| Word                            | What it shows                                                     |
| ------------------------------- | ----------------------------------------------------------------- |
| `platform=windows` or `android` | The title bar of the app, and what differs there                  |
| `empty`                         | The first start without mailboxes                                 |
| `loading`                       | The first download                                                |
| `offline`                       | No connection                                                     |
| `trouble`                       | A mailbox that needs a new sign-in, and one that gets no new mail |
| `unregistered`                  | Outlook in a build without a client ID                            |
| `login` or `setup`              | The pages of the website before the inbox                         |

A mailbox connects with any password, and the login takes every password with ten characters. These words in the address or the password make something else happen: `wrong`, `apppass` (wants an app password), `noimap`, `noserver`, `nobridge`, `cert` (asks about the certificate), `slow` (takes three seconds). An address at a domain with `unknown` in it finds no servers.

### The server

[docs/SERVER.md](docs/SERVER.md) explains how to run the website, with Docker or without, and lists all settings. While you develop, none is needed: `cargo run -p parcel-server` only answers this computer, keeps its data in `data`, and shows the code for the first visit in the console. `cargo run -p parcel-server reset-password` shows a new one.

`deploy` holds the files for Docker. They take the interface and the server from the folder as it is, so nothing has to be built before.

## Checks

| Command                        | What it checks                                                                                                     |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `npm run check`                | Types and Svelte warnings                                                                                          |
| `npm run lint`                 | Formatting, languages, design rules                                                                                |
| `npm test`                     | Tests of the interface                                                                                             |
| `npm run shots`                | Takes pictures of the running demo in many sizes and looks, into `shots/`                                          |
| `npm run e2e`                  | Uses the real website with a real mail server in a browser. The script says what it needs                          |
| `node scripts/phone.mjs <apk>` | Installs the debug app fresh on a connected phone or emulator and tries it, see [docs/ANDROID.md](docs/ANDROID.md) |
| `cargo test`                   | Tests of the engine and the server. Also writes the TypeScript types                                               |
| `cargo clippy --all-targets`   | Rust warnings                                                                                                      |

`cargo test` leaves out `native`, because it needs the webview of the system. Use `cargo check -p parcel-app` for it.

## Structure

See the table in [AGENTS.md](AGENTS.md).
