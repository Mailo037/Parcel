import { tick } from "svelte";
import { notices } from "$lib/state/notices.svelte";
import { Picker } from "./picker.svelte";

/** The question when a mail should go out, or come back. */
export interface WhenQuestion {
  /**
   * `send` comes from the window where a mail is written, `move` from a mail that is planned already.
   * `snooze` is for received mail that goes out of sight until then. Only that one is never answered with "right away".
   */
  mode: "send" | "move" | "snooze";
  /** The time that is set now. Null means right away, and for `snooze` that there is none yet. */
  at: number | null;
  /** The phone shows the switch "Remind me if nobody replies" here. Left out, there is no such switch. */
  remind?: boolean;
  /** Gets the chosen time, or null for right away, and the state of the switch. */
  answer: (at: number | null, remind: boolean) => void;
}

/** Asks for a time: a small window next to `anchor` on the desktop, a sheet from below on the phone. */
class When {
  question = $state.raw<WhenQuestion | null>(null);
  picker = $state.raw<Picker | null>(null);
  open = $state(false);
  anchor: HTMLElement | null = null;

  ask(anchor: HTMLElement | null, question: WhenQuestion): void {
    this.anchor = anchor;
    this.question = question;
    this.picker = new Picker(question);
    this.open = true;
    notices.makeRoom();
  }

  close(): void {
    this.open = false;
    void tick().then(() => this.anchor?.focus({ preventScroll: true }));
  }

  /** Hands over the answer. A time that is over by now keeps the question open. */
  choose(at: number | null): void {
    if (!this.picker || !this.question) return;
    this.picker.late = at !== null && at <= Date.now();
    if (this.picker.late) return;
    this.close();
    this.question.answer(at, this.picker.remind);
  }
}

export const when = new When();
