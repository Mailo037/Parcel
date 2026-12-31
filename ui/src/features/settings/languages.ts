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

/** The flag of the country where a language is most at home: 🇩🇪 for `de`, 🇧🇷 for `pt-BR`. Empty when there is none. */
export function flagOf(code: string): string {
  let region: string | undefined;
  try {
    region = new Intl.Locale(code).maximize().region;
  } catch {
    return "";
  }
  if (!region || !/^[A-Z]{2}$/.test(region)) return "";
  return String.fromCodePoint(...[...region].map((letter) => 0x1f1e6 + letter.charCodeAt(0) - 65));
}

/**
 * Windows draws flags as two letters. Parcel brings its own flags, the same on every system. The browser loads the
 * font only once a flag is on screen.
 */
let flagsAdded = false;
export async function addFlagFont(): Promise<void> {
  if (flagsAdded || typeof FontFace === "undefined") return;
  flagsAdded = true;
  const { default: url } = await import("country-flag-emoji-polyfill/dist/TwemojiCountryFlags.woff2?url");
  document.fonts.add(new FontFace("Parcel Flags", `url(${url})`, { unicodeRange: "U+1F1E6-1F1FF" }));
}
