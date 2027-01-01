# Rules for working on Parcel

Parcel is a mail app: every mailbox in one shared inbox, on Windows, macOS, Linux, Android and iOS, and as a website.

- Look and feel: [DESIGN.md](DESIGN.md). Building, testing, releasing: [BUILD.md](BUILD.md).
- Adding a feature: [docs/FEATURES.md](docs/FEATURES.md). Adding a language: [docs/LANGUAGES.md](docs/LANGUAGES.md). Icons: [docs/ICONS.md](docs/ICONS.md). The Android app: [docs/ANDROID.md](docs/ANDROID.md). The iOS app: [docs/IOS.md](docs/IOS.md).

## Stack

Tauri 2, Svelte 5 with TypeScript, Vite, and a Rust core. One interface for all platforms.

| Folder                 | What it is                                                   | May know                  |
| ---------------------- | ------------------------------------------------------------ | ------------------------- |
| `crates/parcel-model`  | Types that cross the border between core and interface       | nothing                   |
| `crates/parcel-core`   | The mail engine: mailboxes, sync, storage                    | `parcel-model`            |
| `crates/parcel-server` | The website: HTTP around the engine                          | `parcel-core`             |
| `native`               | The app for all systems: a window around the engine          | `parcel-core`             |
| `ui/src/lib`           | Tokens, base components, languages, the bridge to the engine | itself                    |
| `ui/src/features`      | What Parcel can do, one folder per feature                   | `ui/src/lib`, `$features` |
| `ui/src/shell`         | The frame: sidebar, title bar, tab bar                       | `ui/src/lib`, `$features` |

## How the parts talk

- The interface sends `{ method, params }`, for example `mail.list`. In the app this goes through the Tauri command `call`, on the website through `POST /api/call`. The engine gives it to the feature `mail` as `list`.
- The engine sends events without content. The interface answers by asking again.
- Types are written once in Rust. `cargo test -p parcel-model` writes `ui/src/lib/api/types.gen.ts`. Never edit that file.
- Errors are codes. The interface has a sentence for each one under `error.<code>`. `detail` is for the log only.

## Rules

- **Features come and go as a whole.** A feature is a folder plus one line in `features/mod.rs` (Rust) and one in `ui/src/features/index.ts`. Nothing else may have to change. Buttons for things that do not work yet do not exist.
- **English is the main language.** Every text on screen is a key in `ui/src/lib/i18n/locales/en.json`. No text in components. Code, comments and docs are in English.
- **Only base components.** Screens use `ui/src/lib/ui` and tokens. A new look is a new option of a base component, not a copy.
- **Every action has a menu.** Right click on the desktop and long press on the phone open the same menu.
- **Nothing pops.** Things fade, slide or fold. Reduced motion is respected.
- **Mail is private and untrusted.** Passwords and tokens live only in a `SecretStore`, never in the database, a log, an error or an event. Mail content is never logged. HTML from a mail is cleaned in the engine and shown in a frame without scripts. Pictures from the web load only after a click, unless the person turns on loading them in the settings. In spam they always wait for the click.
- **Migrations only grow.** Add SQL steps to the end of a feature's list. Never change one that was released.
- **Changes happen here first.** Marking or moving mail shows at once and is sent to the provider in the background, again after a lost connection.
- `unsafe` is not allowed.
- Update the docs and `CHANGELOG.md` in the same change.
- Commits and pull requests carry no AI credit lines.

## Checks before a pull request

```
npm run check && npm run lint && npm test
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

After a change to the interface, look at it: `npm run demo` in one window, `npm run shots` in another. Check light and dark, Spacious and Compact, a wide and a small window, and a right-to-left language.
