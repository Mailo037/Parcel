import { untrack } from "svelte";

/** The same as the fades of a sender or a time in compose.css. */
const OUT = 130;

/** A value whose changes fade: first the old one goes out, then the new one is shown. */
export class Fade<T> {
  shown = $state.raw() as T;
  out = $state(false);

  constructor(read: () => T) {
    this.shown = untrack(read);
    $effect(() => {
      const next = read();
      // Changed back before the old value was gone.
      this.out = next !== untrack(() => this.shown);
      if (!untrack(() => this.out)) return;
      const timer = setTimeout(() => {
        this.shown = next;
        this.out = false;
      }, OUT);
      return () => clearTimeout(timer);
    });
  }
}
