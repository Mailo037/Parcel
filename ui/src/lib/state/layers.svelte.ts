import { tick } from "svelte";

interface Layer {
  close: () => void;
  /** What had the focus. It gets it back in the end. */
  before: Element | null;
}

/**
 * Everything that lies on top of the screen: sheets, menus, an open mail on the phone.
 * Escape and the back button of the phone always close the topmost one.
 */
class Layers {
  #stack: Layer[] = [];
  count = $state(0);

  /**
   * Registers an open layer and moves the keyboard into it. Returns what to do when it closes.
   * `lowest` is for a page that others open from. When the window turns and it is drawn anew, it stays below them.
   */
  push(close: () => void, el?: HTMLElement, lowest = false): () => void {
    const active = document.activeElement;
    // Opened from a menu that is folding away. The focus goes back to where the menu came from.
    const before = active?.closest("[inert][data-open=false]") ? (this.#stack.at(-1)?.before ?? null) : active;
    const layer: Layer = { close, before };
    const covered = lowest && this.#stack.length > 0;
    if (lowest) this.#stack.unshift(layer);
    else this.#stack.push(layer);
    this.count = this.#stack.length;
    if (el && !covered) {
      void tick().then(() => {
        const first =
          el.querySelector<HTMLElement>("[data-autofocus]") ?? el.querySelector<HTMLElement>("input:not(:disabled), button:not(:disabled)");
        first?.focus({ preventScroll: true });
      });
    }
    return () => {
      this.#stack = this.#stack.filter((other) => other !== layer);
      this.count = this.#stack.length;
      if (layer.before instanceof HTMLElement && layer.before.isConnected) layer.before.focus({ preventScroll: true });
    };
  }

  /** Closes the topmost layer. Returns false when there is none. */
  closeTop(): boolean {
    const top = this.#stack.at(-1);
    top?.close();
    return top !== undefined;
  }
}

export const layers = new Layers();
