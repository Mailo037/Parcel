import { language } from "./language.svelte";

const DAY = 86_400_000;
type When = number | Date;

const cache = new Map<string, Intl.DateTimeFormat>();
function dates(options: Intl.DateTimeFormatOptions): Intl.DateTimeFormat {
  const key = language() + JSON.stringify(options);
  let format = cache.get(key);
  if (!format) cache.set(key, (format = new Intl.DateTimeFormat(language(), options)));
  return format;
}

const midnight = (when: When): number => {
  const day = new Date(when);
  return new Date(day.getFullYear(), day.getMonth(), day.getDate()).getTime();
};

/** Whole calendar days from today: 0 is today, -1 yesterday, 1 tomorrow. Safe across clock changes. */
export const dayDistance = (when: When, now: When = Date.now()): number => Math.round((midnight(when) - midnight(now)) / DAY);

export const number = (value: number): string => new Intl.NumberFormat(language()).format(value);
/** 09:31 or 9:31 AM, whatever the language uses. */
export const time = (when: When): string => dates({ timeStyle: "short" }).format(when);
/** 12 Jan */
export const dayMonth = (when: When): string => dates({ day: "numeric", month: "short" }).format(when);
export const longDate = (when: When): string => dates({ dateStyle: "full", timeStyle: "short" }).format(when);

/** Tue 12 Jan, or with the year when it is another one. */
export function shortDate(when: When, now: When = Date.now()): string {
  const sameYear = new Date(when).getFullYear() === new Date(now).getFullYear();
  return dates(
    sameYear ? { weekday: "short", day: "numeric", month: "short" } : { day: "numeric", month: "short", year: "numeric" },
  ).format(when);
}

/** Today, Yesterday, Tomorrow, or the short date. */
export function dayName(when: When, now: When = Date.now()): string {
  const distance = dayDistance(when, now);
  if (Math.abs(distance) > 1) return shortDate(when, now);
  const word = new Intl.RelativeTimeFormat(language(), { numeric: "auto" }).format(distance, "day");
  const [first = "", ...rest] = Array.from(word);
  return first.toLocaleUpperCase(language()) + rest.join("");
}

export function fileSize(bytes: number): string {
  const units = ["byte", "kilobyte", "megabyte", "gigabyte"] as const;
  let value = bytes;
  let step = 0;
  while (value >= 1000 && step < units.length - 1) {
    value /= 1000;
    step += 1;
  }
  const digits = step > 1 && value < 10 ? 1 : 0;
  return new Intl.NumberFormat(language(), {
    style: "unit",
    unit: units[step],
    unitDisplay: "short",
    maximumFractionDigits: digits,
  }).format(value);
}
