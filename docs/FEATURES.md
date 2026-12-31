# Adding a feature

A feature is one folder in the engine, one in the interface, or both. Removing it means deleting the folders and their two lines.

## In the engine

1. Put the types that the interface sees into `crates/parcel-model/src/<name>.rs` with `#[derive(Serialize, Deserialize, TS)]` and `#[ts(export, export_to = "types.gen.ts")]`. Run `cargo test -p parcel-model`.
2. Create `crates/parcel-core/src/features/<name>/mod.rs` and implement `Feature`:
   - `name` is the first half of the method names, `call` answers them.
   - `migrations` holds SQL for its own tables. Name them after the feature. Other features' tables are off limits, ask the feature instead.
   - `start` begins background work, `stop` ends it.
3. Add it to `all` in `features/mod.rs`. Hand it the features it needs, as `mail` gets `accounts`.

What a feature gets from `Context`:

|                    |                                                                                                |
| ------------------ | ---------------------------------------------------------------------------------------------- |
| `db.run(\|db\| …)` | The SQLite database, away from the async threads                                               |
| `secrets`          | The store for passwords and tokens                                                             |
| `platform`         | Desktop, Phone or Server                                                                       |
| `emit(event)`      | Tells the interface that something changed. A new feature uses `Event::Feature { name, data }` |

`Accounts::access(id)` gives the servers of a mailbox and a working sign-in, with a renewed token if needed. Use it for IMAP and for SMTP.

## In the interface

1. Create `ui/src/features/<name>/` with
   - `api.ts`: one typed function per method, made with `call` from `$lib/api`,
   - `index.ts`: exports a `Feature` from `$lib/feature`. That file explains every place a feature can fill: folders, the main button, pages, menu entries, pages of the settings, something small in the row of a mail, a field above its text, buttons below it, the title bar, shortcuts,
   - `<name>.css` if it needs its own styles, with logical properties and tokens only,
   - `demo.ts`: exports `demo` with sample answers, so that `npm run demo` shows the feature.
2. Add it to the list in `ui/src/features/index.ts`.
3. Put its texts into `ui/src/lib/i18n/locales/en.json`. The other languages show English until somebody translates them, see [LANGUAGES.md](LANGUAGES.md).

What is there already:

|                               |                                                                                                                                                                                   |
| ----------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `$lib/ui/*`                   | Buttons, fields, sheets, switches, segments, stamps, icons, links that open outside, rows to pull aside. `SettingsPart` is a part of a settings page, `SettingRow` one line of it |
| `$lib/state/notices.svelte`   | `say` with undo, `ask` before something final, `fail` for errors                                                                                                                  |
| `$lib/state/menu.svelte`      | `holds` gives an element its menu for right click and long press. The innermost wins, marked text keeps the browser's menu                                                        |
| `$lib/ui/drag`                | `drags` lets something follow a finger or the mouse. `away` and `PullRefresh` beside it are built with it                                                                         |
| `$lib/ui/elastic`             | The springs. `comes` lets the rows of a new list swing in, `arrives` and `leaves` are for one thing, `unfolds` for a row that is new in a list                                    |
| `$lib/ui/marks.svelte`        | `marked` lets the mark on the current one of several things glide. The first child of the box is `<span class="spot">`                                                            |
| `$lib/ui/Turn`                | Exchanges words as a whole, such as a title                                                                                                                                       |
| `$lib/copy`                   | `copy` puts a text into the clipboard and says so, on every platform                                                                                                              |
| `$lib/links`                  | Opens links, and the menu of a link                                                                                                                                               |
| `$lib/state/layers.svelte`    | Everything that lies on top registers here, so that Escape and the back button close the top one                                                                                  |
| `$lib/state/settings.svelte`  | `show` opens the settings, also straight at a page or at an inner page, such as one mailbox                                                                                       |
| `$lib/state/mailboxes.svelte` | The connected mailboxes                                                                                                                                                           |
| `$lib/state/place.svelte`     | The folder and the mailbox that are shown, and which way the last step went. New things come from there                                                                           |
| `$features/inbox/box.svelte`  | The list on screen and the open mail                                                                                                                                              |
