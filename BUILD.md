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

### The server

[docs/SERVER.md](docs/SERVER.md) explains how to run the website, with Docker or without, and lists all settings. While you develop, none is needed: `cargo run -p parcel-server` only answers this computer, keeps its data in `data`, and shows the code for the first visit in the console. `cargo run -p parcel-server reset-password` shows a new one.

`npm run demo` has the login too: `?login` and `?setup`. Every password with ten characters works there.

`deploy` holds the files for Docker. They take the interface and the server from the folder as it is, so nothing has to be built before.

## Checks

| Command                      | What it checks                                                            |
| ---------------------------- | ------------------------------------------------------------------------- |
| `npm run check`              | Types and Svelte warnings                                                 |
| `npm run lint`               | Formatting, complete languages, design rules                              |
| `npm test`                   | Tests of the interface                                                    |
| `npm run shots`              | Takes pictures of the running demo in many sizes and looks, into `shots/` |
| `cargo test`                 | Tests of the engine and the server. Also writes the TypeScript types      |
| `cargo clippy --all-targets` | Rust warnings                                                             |

`cargo test` leaves out `native`, because it needs the webview of the system. Use `cargo check -p parcel-app` for it.

## Structure

See the table in [AGENTS.md](AGENTS.md).
