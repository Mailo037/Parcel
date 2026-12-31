import type { ApiError } from "$lib/api";
import { CallError } from "$lib/api";
import { feel } from "$lib/feel";
import { t, type Key } from "$lib/i18n";

interface Toast {
  text: string;
  undo: (() => void) | null;
  /** Name of the button when it does something else than undo, such as installing a new version. */
  action?: string;
}
interface Question {
  title: string;
  text: string;
  /** Name of the button that does it. */
  yes: string;
  act: () => void;
}

const TOAST_TIME = 6000;
/** "Undo" after "Send" stays this long. The outbox holds the mail a little longer. */
export const SEND_UNDO_TIME = 20_000;

/** Short messages at the bottom, and questions before something that cannot be undone. */
class Notices {
  toast = $state<Toast>({ text: "", undo: null });
  toastOpen = $state(false);
  question = $state<Question | null>(null);
  questionOpen = $state(false);
  #timer: ReturnType<typeof setTimeout> | undefined;
  #time = TOAST_TIME;

  /** `time` is how long the message stays, for an "Undo" that has more time than usual. */
  say(text: string, undo: (() => void) | null = null, time = TOAST_TIME): void {
    clearTimeout(this.#timer);
    this.toast = { text, undo };
    this.toastOpen = true;
    this.#time = time;
    this.go();
  }

  /** A message with a button that does something, instead of one that undoes. */
  offer(text: string, action: string, act: () => void): void {
    clearTimeout(this.#timer);
    this.toast = { text, undo: act, action };
    this.toastOpen = true;
    this.#time = TOAST_TIME;
    this.go();
  }

  /** The message stays as long as somebody points at it, holds it or has the keyboard on it. */
  hold(): void {
    clearTimeout(this.#timer);
  }
  go(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.close(), this.#time);
  }

  /** Whatever opens over the place of the message is more important than one without "Undo". */
  makeRoom(): void {
    if (!this.toast.undo) this.toastOpen = false;
  }

  /** Says what went wrong, in the person's language. */
  fail(error: unknown): void {
    feel("wrong");
    this.say(errorText(CallError.from(error)));
  }

  close(): void {
    this.toastOpen = false;
  }

  undo(): void {
    // The button of a message that fades away still takes the second half of a double click.
    if (!this.toastOpen) return;
    this.close();
    this.toast.undo?.();
  }

  ask(question: Question): void {
    this.question = question;
    this.questionOpen = true;
  }

  answer(yes: boolean): void {
    this.questionOpen = false;
    if (yes) this.question?.act();
  }
}

export const errorText = (error: Pick<ApiError, "code">): string => t(`error.${error.code}` as Key);
export const notices = new Notices();
