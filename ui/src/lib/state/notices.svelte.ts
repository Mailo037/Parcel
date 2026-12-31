import type { ApiError } from "$lib/api";
import { CallError } from "$lib/api";
import { t, type Key } from "$lib/i18n";

interface Toast {
  text: string;
  undo: (() => void) | null;
}
interface Question {
  title: string;
  text: string;
  /** Name of the button that does it. */
  yes: string;
  act: () => void;
}

const TOAST_TIME = 6000;

/** Short messages at the bottom, and questions before something that cannot be undone. */
class Notices {
  toast = $state<Toast>({ text: "", undo: null });
  toastOpen = $state(false);
  question = $state<Question | null>(null);
  questionOpen = $state(false);
  #timer: ReturnType<typeof setTimeout> | undefined;

  say(text: string, undo: (() => void) | null = null): void {
    clearTimeout(this.#timer);
    this.toast = { text, undo };
    this.toastOpen = true;
    this.go();
  }

  /** The message stays as long as somebody has it in the hand. */
  hold(): void {
    clearTimeout(this.#timer);
  }
  go(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.close(), TOAST_TIME);
  }

  /** Says what went wrong, in the person's language. */
  fail(error: unknown): void {
    this.say(errorText(CallError.from(error)));
  }

  close(): void {
    this.toastOpen = false;
  }

  undo(): void {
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
