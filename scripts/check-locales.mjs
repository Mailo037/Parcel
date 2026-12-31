// Compares every language with English: unknown texts, lost placeholders, missing plural forms.
// A text that is not translated yet shows in English. Only a release needs all of them: `--complete`.
import { readFileSync, readdirSync } from "node:fs";

const folder = new URL("../ui/src/lib/i18n/locales/", import.meta.url);
const read = (file) => JSON.parse(readFileSync(new URL(file, folder), "utf8"));
const english = read("en.json");
const problems = [];
const gaps = [];
const complete = process.argv.includes("--complete");

const texts = (message) => (typeof message === "string" ? [message] : Object.values(message));
const placeholders = (text) => [...text.matchAll(/\{(\w+)\}/g)].map((match) => match[1]).sort();
const same = (a, b) => a.length === b.length && a.every((value, index) => value === b[index]);

for (const file of readdirSync(folder)) {
  const code = file.replace(/\.json$/, "");
  const report = (text) => problems.push(`${file}: ${text}`);
  let forms;
  try {
    if (Intl.getCanonicalLocales(code)[0] !== code) report("the file name is not a clean language code");
    forms = new Intl.PluralRules(code).resolvedOptions().pluralCategories;
  } catch {
    report("the file name is not a language code");
    continue;
  }
  const messages = read(file);
  for (const key of Object.keys(messages)) if (!(key in english)) report(`${key} does not exist in English`);
  for (const [key, original] of Object.entries(english)) {
    const message = messages[key];
    if (message === undefined) {
      (complete ? problems : gaps).push(`${file}: ${key} is missing`);
      continue;
    }
    if (typeof message !== typeof original) {
      report(`${key} must be ${typeof original === "string" ? "one text" : "a set of plural forms"}`);
      continue;
    }
    if (typeof message === "object") {
      const missing = forms.filter((form) => !(form in message));
      const unknown = Object.keys(message).filter((form) => !forms.includes(form));
      if (missing.length > 0) report(`${key} needs the plural forms ${missing.join(", ")}`);
      if (unknown.length > 0) report(`${key} has plural forms this language does not use: ${unknown.join(", ")}`);
    }
    // A form such as "one" may leave out the number, because the word says it already.
    const wanted = placeholders(texts(original).at(-1));
    for (const text of texts(message)) {
      const found = placeholders(text);
      const loose = typeof message === "object" ? wanted.filter((name) => name !== "n" || found.includes("n")) : wanted;
      if (!same(found, loose)) report(`${key} has the placeholders [${found}], but needs [${wanted}]`);
      if (text.trim() !== text || text === "") report(`${key} is empty or has spaces around it`);
    }
  }
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
if (gaps.length > 0) console.warn(`${gaps.join("\n")}\n${gaps.length} texts still show in English.`);
console.log(`${readdirSync(folder).length} languages are fine.`);
