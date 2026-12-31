import { tick } from "svelte";

interface Layer {
  close: () => void;
  /** What had the focus. It gets it back in the end. */
  before: Element | null;
  /** The whole window. A step inside of one, such as the calendar, may stand for only a part of it. */
  box: Element | null;
  lowest: boolean;
}

/** Where the keyboard starts in a new layer. */
const first = (el: Element): HTMLElement | null =>
  el.querySelector<HTMLElement>("[data-autofocus]") ?? el.querySelector<HTMLElement>("input:not(:disabled), button:not(:disabled)");
const REACHABLE = "a[href], button:not(:disabled), input:not(:disabled), textarea, [tabindex='0']";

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
   * Pages among themselves keep their order: a mail opened from a search lies above the search.
   */
  push(close: () => void, el?: HTMLElement, lowest = false): () => void {
    const active = document.activeElement;
    // Opened from a menu that is folding away. The focus goes back to where the menu came from.
    const before = active?.closest("[inert][data-open=false]") ? (this.#stack.at(-1)?.before ?? null) : active;
    const box = el?.closest('[role="dialog"], [role="alertdialog"], [role="menu"]') ?? el ?? null;
    const layer: Layer = { close, before, box, lowest };
    const at = lowest ? this.#stack.filter((other) => other.lowest).length : this.#stack.length;
    const covered = at < this.#stack.length;
    this.#stack.splice(at, 0, layer);
    this.count = this.#stack.length;
    if (el && !covered) void tick().then(() => first(el)?.focus({ preventScroll: true }));
    return () => {
      this.#stack = this.#stack.filter((other) => other !== layer);
      this.count = this.#stack.length;
      const { before } = layer;
      const top = this.#stack.at(-1)?.box;
      if (before instanceof HTMLElement && before.isConnected && (!top || top.contains(before))) before.focus({ preventScroll: true });
      // The layer below opened at the same moment, so the keyboard never was in there.
      else if (top && !top.contains(document.activeElement)) first(top)?.focus({ preventScroll: true });
    };
  }

  /** Tab stays inside the topmost layer, because everything behind it is out of reach. */
  tab(event: KeyboardEvent): void {
    const box = this.#stack.at(-1)?.box;
    if (!box) return;
    const all = [...box.querySelectorAll<HTMLElement>(REACHABLE)].filter(
      (item) =>
        item.tabIndex >= 0 && item.offsetParent !== null && !item.closest("[inert]") && getComputedStyle(item).visibility !== "hidden",
    );
    const now = document.activeElement;
    const leaves = now === all.at(event.shiftKey ? 0 : -1) || !box.contains(now);
    if (!leaves) return;
    event.preventDefault();
    all.at(event.shiftKey ? -1 : 0)?.focus();
  }

  /** Closes the topmost layer. Returns false when there is none. */
  closeTop(): boolean {
    const top = this.#stack.at(-1);
    top?.close();
    return top !== undefined;
  }
}

export const layers = new Layers();
