import { language } from "$lib/i18n";

const WEEKS = 6;
/** The calendar draws the months that the engine counts with, whatever calendar the language prefers. */
const text = (options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(language(), { calendar: "gregory", ...options });

export const capital = (word: string): string => {
  const [first = "", ...rest] = Array.from(word);
  return first.toLocaleUpperCase(language()) + rest.join("");
};

/** The first day of the week in a language: 1 is Monday, 7 is Sunday. Monday where the browser does not know. */
export function weekStart(code = language()): number {
  const locale = new Intl.Locale(code) as Intl.Locale & {
    getWeekInfo?: () => { firstDay: number };
    weekInfo?: { firstDay: number };
  };
  return (locale.getWeekInfo?.() ?? locale.weekInfo)?.firstDay ?? 1;
}

export const addDays = (day: Date, by: number): Date => new Date(day.getFullYear(), day.getMonth(), day.getDate() + by);

/** The same day in another month, or its last one: a month after 31 January is 28 February. */
export function addMonths(day: Date, by: number): Date {
  const last = new Date(day.getFullYear(), day.getMonth() + by + 1, 0);
  return new Date(last.getFullYear(), last.getMonth(), Math.min(day.getDate(), last.getDate()));
}

export const monthOf = (day: Date | number): Date => new Date(new Date(day).getFullYear(), new Date(day).getMonth(), 1);
export const sameDay = (a: Date | number, b: Date | number): boolean => new Date(a).toDateString() === new Date(b).toDateString();

const intoWeek = (day: Date, first: number): number => (day.getDay() - first + 7) % 7;

/** The weeks of a month with the days around it. Always six, so that nothing moves from month to month. */
export function monthWeeks(month: Date, first = weekStart()): Date[][] {
  const start = addDays(monthOf(month), -intoWeek(monthOf(month), first));
  return Array.from({ length: WEEKS }, (_, week) => Array.from({ length: 7 }, (_, day) => addDays(start, week * 7 + day)));
}

/** Where a key leads in the calendar. Null for keys that do nothing there. */
export function dayAfterKey(day: Date, key: string, rtl: boolean, first = weekStart()): Date | null {
  switch (key) {
    case "ArrowLeft":
      return addDays(day, rtl ? 1 : -1);
    case "ArrowRight":
      return addDays(day, rtl ? -1 : 1);
    case "ArrowUp":
      return addDays(day, -7);
    case "ArrowDown":
      return addDays(day, 7);
    case "Home":
      return addDays(day, -intoWeek(day, first));
    case "End":
      return addDays(day, 6 - intoWeek(day, first));
    case "PageUp":
      return addMonths(day, -1);
    case "PageDown":
      return addMonths(day, 1);
    default:
      return null;
  }
}

/** Names of the week. Where the short ones are too long for their column, single letters take their place. */
export function weekdays(first = weekStart()): { short: string; long: string }[] {
  const [start] = monthWeeks(new Date(2024, 0, 1), first);
  const names = (weekday: "long" | "short" | "narrow") => start!.map((day) => text({ weekday }).format(day));
  const short = names("short");
  const shown = short.some((name) => Array.from(name).length > 4) ? names("narrow") : short;
  return names("long").map((long, index) => ({ long, short: shown[index]! }));
}

/** January 2027 */
export const monthTitle = (month: Date): string => capital(text({ month: "long", year: "numeric" }).format(month));
/** Tuesday, January 12, for screen readers. */
export const dayTitle = (day: Date): string => text({ weekday: "long", day: "numeric", month: "long" }).format(day);
export const weekdayName = (at: number, weekday: "long" | "short"): string => text({ weekday }).format(at);
