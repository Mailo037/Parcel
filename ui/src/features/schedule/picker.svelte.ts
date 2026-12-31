import { dayDistance, time } from "$lib/i18n";
import { addMonths, monthOf } from "./calendar";
import { parseTime, quickChoices, type QuickChoice } from "./times";
import type { WhenQuestion } from "./when.svelte";

const HALF_HOUR = 30 * 60_000;

/** What is picked while the question is open: a day in the calendar and a time in the field. */
export class Picker {
  readonly quick: QuickChoice[];
  at = $state(0);
  /** What stands in the time field. It is only put into shape when the person is done typing. */
  text = $state("");
  /** The month that the calendar shows. */
  month = $state.raw(monthOf(Date.now()));
  /** The phone: without waiting at all. */
  now = $state(false);
  /** The phone: the calendar has taken the place of the suggestions. */
  own = $state(false);
  remind = $state(false);
  /** Somebody asked for a time that is over. Any other time ends that. */
  late = $state(false);

  constructor(question: WhenQuestion) {
    const snoozing = question.mode === "snooze";
    this.quick = quickChoices(Date.now(), snoozing);
    const known = question.at !== null && question.at > Date.now() ? question.at : null;
    this.pick(known ?? this.quick.find((choice) => choice.id === "tomorrow")!.at);
    this.now = question.at === null && !snoozing;
    this.remind = question.remind ?? false;
  }

  pick(at: number): void {
    this.at = at;
    this.now = false;
    this.late = false;
    this.month = monthOf(at);
    this.tidy();
  }

  pickNow(): void {
    this.now = true;
    this.late = false;
  }

  /** Opens the calendar. */
  pickOther(): void {
    this.now = false;
    this.own = true;
  }

  /** Another day at the same time. Days that are over count as today. */
  pickDay(day: Date): void {
    const on = dayDistance(day) < 0 ? new Date() : day;
    const clock = new Date(this.at);
    this.pick(new Date(on.getFullYear(), on.getMonth(), on.getDate(), clock.getHours(), clock.getMinutes()).getTime());
  }

  type(text: string): void {
    this.text = text;
    this.late = false;
    const clock = parseTime(text);
    if (!clock) return;
    const day = new Date(this.at);
    this.at = new Date(day.getFullYear(), day.getMonth(), day.getDate(), clock.hour, clock.minute).getTime();
  }

  /** Shows the time in the way of the language, and brings back the last good one after a slip. */
  tidy(): void {
    this.text = time(this.at);
  }

  /** Half an hour earlier or later. Never into a day that is over. */
  shift(by: 1 | -1): void {
    const at = this.at + by * HALF_HOUR;
    if (dayDistance(at) >= 0) this.pick(at);
  }

  get firstMonth(): boolean {
    return this.month <= monthOf(Date.now());
  }

  turn(by: 1 | -1): void {
    if (by > 0 || !this.firstMonth) this.month = addMonths(this.month, by);
  }
}
