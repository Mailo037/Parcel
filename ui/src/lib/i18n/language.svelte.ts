import en from "./locales/en.json";

export type Forms = Partial<Record<Intl.LDMLPluralRule, string>>;
export type Messages = Record<string, string | Forms>;

export interface Language {
  /** BCP 47 code, the same as the file name. */
  code: string;
  /** The language's name in itself, for example "Deutsch". */
  name: string;
}

/** Every file in `locales` is a language. Adding one needs nothing but the file. */
const files = import.meta.glob<Messages>("./locales/*.json", { import: "default" });
const codeOf = (path: string) => path.slice(path.lastIndexOf("/") + 1, -".json".length);

function nameOf(code: string): string {
  const name = new Intl.DisplayNames([code], { type: "language", languageDisplay: "standard" }).of(code) ?? code;
  const [first = "", ...rest] = Array.from(name);
  return first.toLocaleUpperCase(code) + rest.join("");
}

export const languages: Language[] = Object.keys(files)
  .map((path) => ({ code: codeOf(path), name: nameOf(codeOf(path)) }))
  .sort((a, b) => a.name.localeCompare(b.name));

const STORE = "parcel.language";
const RIGHT_TO_LEFT = new Set(["ar", "fa", "he", "ur", "ps", "yi", "ckb", "sd", "ug", "dv"]);

const state = $state<{ code: string; own: string | null; messages: Messages }>({ code: "en", own: null, messages: en });

/** The language on screen. */
export const language = (): string => state.code;
export const messages = (): Messages => state.messages;
export const english: Messages = en;
/** The person's own choice, or null when Parcel follows the system. */
export const chosenLanguage = (): string | null => state.own;
export const direction = (code = state.code): "ltr" | "rtl" => (RIGHT_TO_LEFT.has(new Intl.Locale(code).language) ? "rtl" : "ltr");

/** Finds the best language Parcel has: `de-AT` takes `de`, `zh-TW` takes `zh-Hant`, `pt` takes `pt-BR`. */
export function match(wanted: readonly string[], known: readonly string[] = languages.map((l) => l.code)): string {
  for (const tag of wanted) {
    let locale: Intl.Locale;
    try {
      locale = new Intl.Locale(tag);
    } catch {
      continue;
    }
    const full = locale.maximize();
    const candidates = [
      `${locale.language}-${locale.region}`,
      `${full.language}-${full.script}`,
      locale.language,
      `${full.language}-${full.region}`,
    ];
    const hit = candidates.find((code) => known.includes(code));
    if (hit) return hit;
    const sibling = known.find((code) => {
      const other = new Intl.Locale(code).maximize();
      return other.language === full.language && other.script === full.script;
    });
    if (sibling) return sibling;
  }
  return "en";
}

async function load(code: string): Promise<void> {
  const file = files[`./locales/${code}.json`];
  if (!file) return;
  const loaded = await file();
  state.messages = loaded;
  state.code = code;
}

/** `null` follows the system again. */
export async function setLanguage(code: string | null): Promise<void> {
  state.own = code;
  try {
    if (code) localStorage.setItem(STORE, code);
    else localStorage.removeItem(STORE);
  } catch {
    // Private windows may refuse to store anything. The choice then lasts until the page closes.
  }
  await load(code ?? match(navigator.languages));
}

export async function startLanguage(): Promise<void> {
  let own: string | null = null;
  try {
    own = localStorage.getItem(STORE);
  } catch {
    // See above.
  }
  state.own = own && languages.some((l) => l.code === own) ? own : null;
  await load(state.own ?? match(navigator.languages));
  addEventListener("languagechange", () => {
    if (!state.own) void load(match(navigator.languages));
  });
}
