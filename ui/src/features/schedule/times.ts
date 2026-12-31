import { dayDistance, dayMonth, language, shortDate, t, time } from "$lib/i18n";
import { capital, weekdayName } from "./calendar";

const MINUTE = 60_000;
/** A suggestion for today has to be at least this far ahead. */
const AHEAD = 30 * MINUTE;

export interface QuickChoice {
  id: "hour" | "afternoon" | "evening" | "tomorrow" | "monday";
  at: number;
}

/**
 * The suggestions. They count in calendar days, so a day with a clock change does no harm. Mail that is snoozed should
 * be out of the way for a while, so an hour is too short for it, and the evening is worth a suggestion of its own.
 */
export function quickChoices(now = Date.now(), snoozing = false): QuickChoice[] {
  const today = new Date(now);
  const on = (days: number, hour: number) => new Date(today.getFullYear(), today.getMonth(), today.getDate() + days, hour).getTime();
  const untilMonday = (8 - today.getDay()) % 7 || 7;
  const all: QuickChoice[] = [
    { id: "afternoon", at: on(0, 14) },
    { id: "evening", at: on(0, 18) },
  ];
  const later = all.filter((choice) => choice.at - now >= AHEAD);
  const hour = Math.ceil((now + 60 * MINUTE) / (5 * MINUTE)) * 5 * MINUTE;
  return [
    ...(snoozing ? later : [{ id: "hour" as const, at: hour }, ...later.slice(0, 1)]),
    { id: "tomorrow", at: on(1, 8) },
    // On Sunday this is tomorrow already.
    ...(untilMonday > 1 ? [{ id: "monday" as const, at: on(untilMonday, 8) }] : []),
  ];
}

const DIGIT = /\p{Nd}/u;
/** Turns the digits of every script into 0 to 9. In Unicode each script has its ten digits in a row. */
const plainDigits = (typed: string): string =>
  typed.replace(new RegExp(DIGIT, "gu"), (digit) => {
    let value = 0;
    while (DIGIT.test(String.fromCodePoint(digit.codePointAt(0)! - value - 1))) value += 1;
    return String(value);
  });
const bare = (words: string): string => words.replace(/[^\p{L}\p{M}]/gu, "").toLowerCase();

/** The hours that go with words such as "PM", "p", "in the evening" or "下午". */
function hoursFor(words: string, code: string): number[] {
  const ways: Intl.DateTimeFormatOptions[] = [
    { timeStyle: "short", hour12: true },
    { hour: "numeric", minute: "2-digit", hour12: true },
    { hour: "numeric", hour12: true, dayPeriod: "long" },
  ];
  const formats = ways.map((way) => new Intl.DateTimeFormat(code, way));
  const named = (hour: number) =>
    formats.map((format) => {
      const parts = format.formatToParts(new Date(2027, 0, 1, hour));
      return bare(parts.find((part) => part.type === "dayPeriod")?.value ?? "");
    });
  const all = Array.from({ length: 24 }, (_, hour) => hour);
  return all.filter((hour) => [...named(hour), ...(hour < 12 ? ["am", "a"] : ["pm", "p"])].includes(words));
}

/** Words that only say that this is a time: "14 h", "8 Uhr", "9 godz.", "2点30分". */
function unitWords(code: string): Set<string> {
  const words = ["uhr", "h", "hrs", "oclock", "kl", "点", "點", "分", "時", "时", "시", "분"];
  for (const unit of ["hour", "minute"])
    for (const unitDisplay of ["long", "short", "narrow"] as const) {
      const format = new Intl.NumberFormat(code, { style: "unit", unit, unitDisplay });
      // Several numbers, because some languages have a plural form for each of them.
      for (const n of [1, 2, 5]) words.push(...format.formatToParts(n).map((part) => bare(part.type === "unit" ? part.value : "")));
    }
  return new Set(words.filter(Boolean));
}

/**
 * Words before a time that change nothing: "at 8", "um 8", "a las 8". Any other word there makes the time unknown,
 * because in many languages "half 8" is half past seven.
 */
const BEFORE = new Set(
  (
    "at um om à as às a al alle la las le les ore ora klo kello kl klokken klockan o godz godzinie v ve в во о об у u la saat " +
    "pukul jam lúc στις στη στην الساعة في ساعت בשעה เวลา"
  ).split(" "),
);
/** Chinese, Japanese and Korean write their units without a space. */
const JOINED = /[\p{sc=Han}\p{sc=Hangul}]/u;
/** What stands between hours and minutes. "9-12" is something else. */
const BETWEEN = /^[\s\p{Cf}.:,：∶]*$/u;

export interface Clock {
  hour: number;
  minute: number;
}

/**
 * What people type for a time: 14:30, 1430, 14.30, 2:30 pm, 9, 8 in the evening. Null when it is none, and also
 * when there is a word that Parcel does not know: it could change the time.
 */
export function parseTime(typed: string, code = language()): Clock | null {
  const found = /^(\D*)(\d{1,2})(?:(\D{0,12})(\d{2}))?(\D*)$/.exec(plainDigits(typed));
  if (!found) return null;
  const [, start = "", hours = "", middle = "", minutes = "0", end = ""] = found;
  let hour = Number(hours);
  const minute = Number(minutes);
  if (hour > 23 || minute > 59) return null;

  const units = unitWords(code);
  const joined = [...units].filter((unit) => JOINED.test(unit)).sort((a, b) => b.length - a.length);
  const split = (text: string) =>
    text
      .split(/\s+/)
      .map((word) => joined.reduce((left, unit) => left.replace(unit, ""), bare(word)))
      .filter((word) => word && !units.has(word));
  if (split(middle).length > 0 || !BETWEEN.test(middle.replace(/[\p{L}\p{M}]/gu, ""))) return null;
  const [before, after] = [split(start), split(end)];
  const rest = [...before.filter((word) => !BEFORE.has(word)), ...after];
  if (rest.length === 0) return { hour, minute };

  const half = [rest, [...before, ...after]].map((words) => hoursFor(words.join(""), code)).find((all) => all.length > 0);
  if (!half) return null;
  if (hour <= 12) {
    // "8 at night" is in the evening, although the night of this language begins at nine.
    const away = (from: number) => Math.min(...half.map((to) => Math.min(Math.abs(to - from), 24 - Math.abs(to - from))));
    const morning = hour % 12;
    hour = away(morning) <= away(morning + 12) ? morning : morning + 12;
  }
  return { hour, minute };
}

type Word = "yesterday" | "today" | "tomorrow" | "weekday" | "date";
function wordFor(at: number, now: number): Word {
  const distance = dayDistance(at, now);
  if (distance === 0) return "today";
  if (distance === 1) return "tomorrow";
  if (distance === -1) return "yesterday";
  return distance > 1 && distance < 7 ? "weekday" : "date";
}

/** "Today, 14:00" for a label of its own. */
export function whenLabel(at: number, now = Date.now()): string {
  const word = wordFor(at, now);
  return t(`when.${word}`, { time: time(at), day: capital(word === "weekday" ? weekdayName(at, "long") : shortDate(at, now)) });
}

/** "today, 14:00" for the middle of a sentence. */
export function whenInText(at: number, now = Date.now()): string {
  const word = wordFor(at, now);
  return t(`when.${word}_in_text`, { time: time(at), day: word === "weekday" ? weekdayName(at, "long") : shortDate(at, now) });
}

/** The time beside a suggestion. The day is only there when it is not today. */
export function whenShort(at: number, now = Date.now()): string {
  const distance = dayDistance(at, now);
  if (distance === 0) return time(at);
  return t("when.short", { time: time(at), day: distance > 0 && distance < 7 ? weekdayName(at, "short") : dayMonth(at) });
}
