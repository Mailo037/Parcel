import type { SaveDraft } from "$lib/api";
import { notices } from "$lib/state/notices.svelte";
import { saveDraft } from "./api";

const PAUSE = 800;

/** Keeps the draft in the engine up to date: a moment after the last change, and never with two calls at once. */
export class Saver {
  readonly #read: () => SaveDraft;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #running: Promise<void> = Promise.resolve();
  /** What does not have to be saved again. */
  #known: string;
  #complained = false;

  constructor(read: () => SaveDraft) {
    this.#read = read;
    this.#known = JSON.stringify(read());
  }

  /** Something changed. */
  soon(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.now().catch((error: unknown) => {
        if (!this.#complained) notices.fail(error);
        this.#complained = true;
      });
    }, PAUSE);
  }

  /** Saves what is not saved yet. `always` does it even when nothing changed. */
  now(always = false): Promise<void> {
    clearTimeout(this.#timer);
    const turn = this.#running.then(async () => {
      const draft = this.#read();
      const text = JSON.stringify(draft);
      if (text === this.#known && !always) return;
      await saveDraft(draft);
      this.#known = text;
      this.#complained = false;
    });
    this.#running = turn.catch(() => {});
    return turn;
  }
}
