import type { Language } from "$lib/i18n";

/** Without accents and capitals, so that "turkce" finds "Türkçe". */
export const plain = (text: string): string =>
  text
    .normalize("NFD")
    .replace(/\p{Mn}/gu, "")
    .toLocaleLowerCase("en")
    .replace(/ı/g, "i");

const cache = new Map<string, Intl.DisplayNames>();
/** What a language is called in another one: "German" for `de` in English. */
export function nameIn(code: string, language: string): string {
  let names = cache.get(language);
  if (!names) cache.set(language, (names = new Intl.DisplayNames([language], { type: "language", languageDisplay: "standard" })));
  return names.of(code) ?? code;
}

/** Finds a language by its own name, by its name in the language on screen, in English, or by its code. */
export function findLanguages(all: readonly Language[], words: string, language: string): Language[] {
  const wanted = plain(words).split(/\s+/).filter(Boolean);
  return all.filter(({ code, name }) => {
    const text = plain(`${name} ${nameIn(code, language)} ${nameIn(code, "en")} ${code}`);
    return wanted.every((word) => text.includes(word));
  });
}
