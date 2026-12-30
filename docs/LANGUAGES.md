# Adding a language

1. Copy `ui/src/lib/i18n/locales/en.json` to `<code>.json` in the same folder. The code is the shortest that is clear: `fr`, `pt-BR`, `zh-Hant`.
2. Translate the values. Keep the keys and everything in curly braces.
3. A value with several forms, such as `"one"` and `"other"`, needs every plural form of the language. `npm run lint` names the missing ones.

That is all. Parcel finds the file, shows the language under its own name in the settings and picks it when the system uses it. Right-to-left languages mirror the interface.

Good to know:

- Buttons and folder names have little room. Pick the short word that mail apps in this language use.
- Texts end without a full stop unless they have more than one sentence.
- "Parcel" and names of providers stay as they are.
- A text that is missing shows in English. `npm run lint` lists the gaps, and a release needs all of them filled.
