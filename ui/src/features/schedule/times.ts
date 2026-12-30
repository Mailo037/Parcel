import { dayDistance, dayMonth, language, shortDate, t, time } from "$lib/i18n";
import { capital, weekdayName } from "./calendar";

const MINUTE = 60_000;
/** A suggestion for today has to be at least this far ahead. */
const AHEAD = 30 * MINUTE;

export interface QuickChoice {
  id: "hour" | "afternoon" | "evening" | "tomorrow" | "monday";
  at: number;
}

/** The suggestions. They count in calendar days, so a day with a clock change does no harm. */
export function quickChoices(now = Date.now()): QuickChoice[] {
  const today = new Date(now);
  const on = (days: number, hour: number) => new Date(today.getFullYear(), today.getMonth(), today.getDate() + days, hour).getTime();
  const untilMonday = (8 - today.getDay()) % 7 || 7;
  const later: QuickChoice[] = [
    { id: "afternoon", at: on(0, 14) },
    { id: "evening", at: on(0, 18) },
  ];
  return [
    { id: "hour", at: Math.ceil((now + 60 * MINUTE) / (5 * MINUTE)) * 5 * MINUTE },
    ...later.filter((choice) => choice.at - now >= AHEAD).slice(0, 1),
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

/** What the language and people in general call the part of the day around an hour: "PM", "pm", "p", "下午". */
function dayParts(hour: number, code: string): string[] {
  const parts = new Intl.DateTimeFormat(code, { timeStyle: "short", hour12: true }).formatToParts(new Date(2027, 0, 1, hour));
  const own = parts.find((part) => part.type === "dayPeriod")?.value ?? "";
  return [bare(own), ...(hour < 12 ? ["am", "a"] : ["pm", "p"])];
}

export interface Clock {
  hour: number;
  minute: number;
}

/** What people type for a time: 14:30, 1430, 14.30, 2:30 pm, 9. Null when it is none. */
export function parseTime(typed: string, code = language()): Clock | null {
  const found = /^(\D*)(\d{1,2})(?:\D{0,5}(\d{2}))?(\D*)$/.exec(plainDigits(typed));
  if (!found) return null;
  let hour = Number(found[2]);
  const minute = Number(found[3] ?? 0);
  const words = bare(found[1]! + found[4]!);
  if (words && hour >= 1 && hour <= 12) {
    const half = [0, 12].map((offset) => (hour % 12) + offset);
    hour = half.find((candidate) => dayParts(candidate, code).includes(words)) ?? hour;
  }
  return hour < 24 && minute < 60 ? { hour, minute } : null;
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
