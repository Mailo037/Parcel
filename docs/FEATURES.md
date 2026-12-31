# Adding a feature

A feature is one folder in the engine, one in the interface, or both. Removing it means deleting the folders and their two lines.

## In the engine

1. Put the types that the interface sees into `crates/parcel-model/src/<name>.rs` with `#[derive(Serialize, Deserialize, TS)]` and `#[ts(export, export_to = "types.gen.ts")]`. Run `cargo test -p parcel-model`.
2. Create `crates/parcel-core/src/features/<name>/mod.rs` and implement `Feature`:
   - `name` is the first half of the method names, `call` answers them. A call runs to its end, also when the browser that asked has left.
   - `migrations` holds SQL for its own tables. Name them after the feature. Other features' tables are off limits, ask the feature instead.
   - `start` begins background work, `stop` ends it.
   - `catch_up` does what waited while Parcel was closed, and `wake_at` says when the phone has to wake it again.
3. Add it to `all` in `features/mod.rs`. Hand it the features it needs, as `mail` gets `accounts`.

What a feature gets from `Context`:

|                    |                                                                                                                    |
| ------------------ | ------------------------------------------------------------------------------------------------------------------ |
| `db.run(\|db\| …)` | The SQLite database, away from the async threads. `run_synced` is for the rare write that must survive a power cut |
| `secrets`          | The store for passwords and tokens                                                                                 |
| `platform`         | Desktop, Phone or Server                                                                                           |
| `emit(event)`      | Tells the interface that something changed. A new feature uses `Event::Feature { name, data }`                     |
| `data_dir`         | The folder of the database, for files of a feature such as a downloaded update. Empty in tests                     |

`Accounts::access(id)` gives the servers of a mailbox and a working sign-in, with a renewed token if needed. Use it for IMAP and for SMTP.

Mail leaves only through the outbox of the feature `schedule`. [SENDING.md](SENDING.md) explains it.

Snoozing is a thing of this Parcel only, because IMAP knows nothing like it:

- Other mail programs, and Parcel on another device, still show a snoozed mail where it is. Coming back is a real change: from then on the mail is in the inbox and unread everywhere.
- A snoozed mail that somebody moves with another device does not come back. Parcel has to know of the move for that. After a longer pause it looks at the inbox first, but not at the archive, and on a phone in the background the mail comes back before Parcel looks at anything.

## In the interface

1. Create `ui/src/features/<name>/` with
   - `api.ts`: one typed function per method, made with `call` from `$lib/api`,
   - `index.ts`: exports a `Feature` from `$lib/feature`. That file explains every place a feature can fill: folders, the main button, pages, menu entries (also for a person in the head of a mail), things to do with mail such as snoozing it, pages of the settings, something small in the row of a mail, a field above its text, buttons below it, the title bar, the head of the phone and the row below its mailboxes, shortcuts,
   - a page of the settings lists in `finds` the names of what stands on it, so that the search of the settings finds them,
   - `<name>.css` if it needs its own styles, with logical properties and tokens only,
   - `demo.ts`: exports `demo` with sample answers, so that `npm run demo` shows the feature.
2. Add it to the list in `ui/src/features/index.ts`.
3. Put its texts into `ui/src/lib/i18n/locales/en.json`. The other languages show English until somebody translates them, see [LANGUAGES.md](LANGUAGES.md).

What is there already:

|                               |                                                                                                                                                                                                                      |
| ----------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `$lib/ui/*`                   | Buttons, fields, sheets, switches, segments, stamps, icons, links that open outside, rows to pull aside. `SettingsPart` is a part of a settings page, `SettingRow` one line of it                                    |
| `$lib/ui/SnapSheet.svelte`    | The sheet of a phone page whose head goes away step by step. The shell puts every list into one, so a `List` brings only rows                                                                                        |
| `$lib/state/notices.svelte`   | `say` with undo, `ask` before something final, `fail` for errors                                                                                                                                                     |
| `$lib/state/menu.svelte`      | `holds` gives an element its menu for right click and long press. The innermost wins, marked text keeps the browser's menu. An item with `checked` is turned on and off, and the menu stays open                     |
| `$lib/ui/drag`                | `drags` lets something follow a finger or the mouse. `away` and `PullRefresh` beside it are built with it                                                                                                            |
| `$lib/ui/elastic`             | The springs. `comes` lets the rows of a new list swing in, `arrives` and `leaves` are for one thing, `unfolds` for a row that is new in a list                                                                       |
| `$lib/ui/marks.svelte`        | `marked` lets the mark on the current one of several things glide. The first child of the box is `<span class="spot">`                                                                                               |
| `$lib/ui/Turn`                | Exchanges words as a whole, such as a title                                                                                                                                                                          |
| `$lib/ui/fits`                | Makes a line smaller when it is too long for its place, such as the name of a folder in another language                                                                                                             |
| `$lib/feel`                   | `feel` lets the phone answer with a short touch. Buttons, switches and choices already do it by themselves                                                                                                           |
| `$lib/copy`                   | `copy` puts a text into the clipboard and says so, on every platform                                                                                                                                                 |
| `$lib/links`                  | Opens links, and the menu of a link                                                                                                                                                                                  |
| `$lib/state/viewer.svelte`    | `viewer.show` opens a picture or a text inside Parcel, with zoom and a button to save it. `sightOf` tells whether Parcel can show a file. `$lib/ui/preview` puts a small copy of a picture over the icon of its file |
| `$lib/state/layers.svelte`    | Everything that lies on top registers here, so that Escape and the back button close the top one and Tab stays inside                                                                                                |
| `$lib/ui/Marked.svelte`       | A text with the words of a search marked, without regard to capitals and accents                                                                                                                                     |
| `$lib/state/settings.svelte`  | `show` opens the settings, also straight at a page or at an inner page, such as one mailbox                                                                                                                          |
| `$lib/state/mailboxes.svelte` | The connected mailboxes                                                                                                                                                                                              |
| `$lib/state/place.svelte`     | The folder and the mailbox that are shown, and which way the last step went. New things come from there                                                                                                              |
| `$features/inbox/box.svelte`  | The list on screen and the open mail. `change` does something to mail that leaves the list or stays in it, with Undo. A `Lens` puts another list in place of the folder, as the search does                          |
| `$features/compose`           | `write` opens the window for a new mail or an answer, `resume` goes on with one                                                                                                                                      |
| `$features/schedule`          | `when.ask` asks for a time to send mail or to bring it back, `whenInText` and `whenLabel` put one into words                                                                                                         |
