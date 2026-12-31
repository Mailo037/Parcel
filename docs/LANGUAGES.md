# Adding a language

1. Copy `ui/src/lib/i18n/locales/en.json` to `<code>.json` in the same folder. The code is the shortest that is clear: `fr`, `pt-BR`, `zh-Hant`.
2. Translate the values. Keep the keys and everything in curly braces.
3. A value with several forms, such as `"one"` and `"other"`, needs every plural form of the language. `npm run lint` names the missing ones.

4. Parcel finds codes in mail by the words around them. Add those of the language to `crates/parcel-core/src/features/mail/content/code/terms.rs`, and a few sample mails with invented names to `content/tests/codes.rs` beside it. Mail from English services works without this.

That is all. Parcel finds the file, shows the language under its own name and with the flag of its country (from `Intl.Locale`) in the settings and picks it when the system uses it. Right-to-left languages mirror the interface.

English is the original. All other languages were translated and read a second time by a machine, and the words around codes come from one too. Corrections by native speakers are very welcome: change the text in the file, nothing else is needed.

Good to know:

- Signing in means a mailbox at its provider, logging in means the website of Parcel. A language with one word for both uses it for both.
- `{name}` is the name of a mailbox under `mailboxes`, and of a file under `files`. Build the sentence so that it stays correct for every name.
- `mailboxes.connected` counts mailboxes, `list.unread` counts mails. The stamps are pictures on a postage stamp: a house, a padlock, a pencil, a boat, mountains.
- Buttons and folder names have little room. Pick the short word that mail apps in this language use.
- Texts end without a full stop unless they have more than one sentence.
- "Parcel" and names of providers stay as they are.
- A text that is missing shows in English. `npm run lint` lists the gaps, and a release needs all of them filled.
