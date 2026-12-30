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

| Command                                        | What it does                                                                                                        |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `npm run demo`                                 | The interface with sample mail in the browser, no engine needed. `?platform=windows` shows the title bar of the app |
| `npm run tauri dev`                            | The native app                                                                                                      |
| `cargo run -p parcel-server` and `npm run dev` | The website with a real engine, at http://127.0.0.1:5173                                                            |

The native app is built from `native`. The website is `npm run build` plus `cargo build --release -p parcel-server`.

### Settings of the server

| Variable      | Meaning                                                  | Default   |
| ------------- | -------------------------------------------------------- | --------- |
| `PARCEL_DATA` | Folder for the database and the vault with the passwords | `data`    |
| `PARCEL_UI`   | Folder with the built interface                          | `ui/dist` |
| `RUST_LOG`    | How much is logged                                       | `info`    |

The server only answers this computer until it has a login.

## The Windows app

```
npx tauri build
```

builds the installer into `target/release/bundle/nsis`. It installs for the current user and speaks the language of the system. On Linux the same command with `--target x86_64-pc-windows-gnu` works when `mingw-w64`, `nsis` and that Rust target are installed. That installer is good for a test, releases come from Windows.

The security policy (CSP) only counts in a built app, not in `npm run tauri dev`. So look at a change to frames, pictures or links in the app that `npx tauri build --debug --no-bundle` makes. This also works on Linux, with `libwebkit2gtk-4.1-dev`.

### Sign-in pages of Google and Microsoft

They need client IDs. Parcel reads them from the environment when it starts, or else keeps the ones that were in the environment when it was built. Without them it offers only passwords.

| Variable                      | Meaning                                                                                                              |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `PARCEL_GOOGLE_CLIENT_ID`     | Google Cloud, Google Auth Platform, Clients: a client of the type "Desktop app"                                      |
| `PARCEL_GOOGLE_CLIENT_SECRET` | Belongs to the ID. Google does not treat it as a secret in a desktop app, but asks for it                            |
| `PARCEL_MICROSOFT_CLIENT_ID`  | Microsoft Entra, App registrations: `http://localhost` for "Mobile and desktop applications", public clients allowed |

### Where the app keeps things

| What                                                     | Windows                                     |
| -------------------------------------------------------- | ------------------------------------------- |
| Mail (`parcel.db`) and the encrypted passwords (`vault`) | `%LOCALAPPDATA%\app.parcel.mail`            |
| The key of the vault                                     | Credential Manager, `vault.app.parcel.mail` |
| Size and position of the window                          | `%APPDATA%\app.parcel.mail`                 |

A vault whose key is gone is renamed to `vault-<time>.old`, and the mailboxes ask for their passwords again. On Linux the key lies in the Secret Service, or in `vault.key` beside the vault when there is none.

## Checks

| Command                      | What it checks                                                            |
| ---------------------------- | ------------------------------------------------------------------------- |
| `npm run check`              | Types and Svelte warnings                                                 |
| `npm run lint`               | Formatting, complete languages, design rules                              |
| `npm test`                   | Tests of the interface                                                    |
| `npm run shots`              | Takes pictures of the running demo in many sizes and looks, into `shots/` |
| `cargo test`                 | Tests of the engine and the server. Also writes the TypeScript types      |
| `cargo clippy --all-targets` | Rust warnings                                                             |

`cargo test` leaves out `native`, because it needs the webview of the system. Use `cargo clippy -p parcel-app --all-targets` and `cargo test -p parcel-app` for it.

On GitHub, `check.yml` runs all of this for every pull request. `windows.yml` tests the app on Windows and attaches the installer to the run, unsigned.

## Releases

1. Set the new version in `Cargo.toml`, under `[workspace.package]`.
2. Give `CHANGELOG.md` a heading for it, for example `## 1.2.0`, with what is new.
3. Merge that into `main`. `release.yml` builds and signs the app and publishes it with the text from the changelog. It does nothing when the version has no text or is released already.

These belong into the settings of the repository, under "Secrets and variables", "Actions":

| Name                                                    | Kind     | Meaning                                       |
| ------------------------------------------------------- | -------- | --------------------------------------------- |
| `WINDOWS_CERTIFICATE`                                   | Secret   | The certificate with its key (PFX), as base64 |
| `WINDOWS_CERTIFICATE_PASSWORD`                          | Secret   | The password of that file                     |
| `PARCEL_GOOGLE_CLIENT_SECRET`                           | Secret   | See above, may be missing                     |
| `PARCEL_GOOGLE_CLIENT_ID`, `PARCEL_MICROSOFT_CLIENT_ID` | Variable | See above, may be missing                     |

A release without the certificate stops with an error. `[Convert]::ToBase64String([IO.File]::ReadAllBytes("parcel.pfx"))` in PowerShell turns the file into text.

## Structure

See the table in [AGENTS.md](AGENTS.md).
