import type en from "./locales/en.json";
import { number } from "./format";
import { english, language, messages, type Forms } from "./language.svelte";

export type Key = keyof typeof en;
export type Values = Record<string, string | number>;

/**
 * The text for a key in the current language. `{name}` is replaced by the value of that name.
 * A text with plural forms picks its form by the value `n`. A missing text falls back to English.
 */
export function t(key: Key, values: Values = {}): string {
  const own = messages()[key];
  const code = own === undefined ? "en" : language();
  const entry = own ?? english[key];
  if (entry === undefined) return key;
  const text = typeof entry === "string" ? entry : pick(entry, code, Number(values.n ?? 0));
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const value = values[name];
    if (value === undefined) return whole;
    return typeof value === "number" ? number(value) : value;
  });
}

function pick(forms: Forms, code: string, n: number): string {
  return forms[new Intl.PluralRules(code).select(n)] ?? forms.other ?? "";
}
