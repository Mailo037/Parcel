import { tick, untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import { direction } from "$lib/i18n";

/** The four edges of a mark, inside of the box that it belongs to. */
export interface Edges {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** On a long way a light spring would swing too far over the goal. */
const HOP = 130;
const LONG = 420;

/** Puts a mark somewhere. The edge that goes ahead is faster than the one behind it, so the mark stretches on its way. */
export function puts(mark: HTMLElement, to: Edges): void {
  const old = (name: string) => parseFloat(mark.style.getPropertyValue(name)) || 0;
  const way = to.left - old("--ml") + to.top - old("--mt");
  mark.dataset.goes = way < 0 ? "back" : "on";
  mark.style.setProperty("--by", `var(--${Math.abs(way) < HOP ? "bounce" : Math.abs(way) < LONG ? "spring" : "glide"})`);
  mark.style.setProperty("--ml", `${to.left}px`);
  mark.style.setProperty("--mr", `${to.right}px`);
  mark.style.setProperty("--mt", `${to.top}px`);
  mark.style.setProperty("--mb", `${to.bottom}px`);
}

function edges(el: HTMLElement, box: HTMLElement): Edges {
  let [left, top] = [0, 0];
  for (let at: HTMLElement | null = el; at && at !== box; at = at.offsetParent as HTMLElement | null) {
    left += at.offsetLeft;
    top += at.offsetTop;
  }
  return { left, right: left + el.offsetWidth, top, bottom: top + el.offsetHeight };
}

/**
 * For a box with several things of which one is on. Its first child is the mark, a `<span class="spot">`, and it glides
 * to what `selector` finds whenever `on` changes. When only the layout changes, the mark is there at once.
 */
export const marked =
  (on: () => unknown, selector = '[data-on="true"]'): Attachment<HTMLElement> =>
  (box) => {
    const mark = box.firstElementChild as HTMLElement;
    let last: Edges | undefined;
    const look = (glides: boolean) => {
      const on = box.querySelector<HTMLElement>(selector);
      const now = on?.offsetWidth ? edges(on, box) : undefined;
      if (now && last && (Object.keys(now) as (keyof Edges)[]).every((edge) => now[edge] === last![edge])) return;
      if (now) {
        // Where the row of things starts and ends. It can be longer than its box.
        const ends = [box.children[1], box.lastElementChild].map((child) => edges(child as HTMLElement, box));
        mark.style.setProperty("--from", `${Math.min(...ends.map((end) => end.left))}px`);
        mark.style.setProperty("--end", `${Math.max(...ends.map((end) => end.right))}px`);
        // From nowhere there is no way to show.
        mark.dataset.still = String(!glides || !last);
        puts(mark, now);
        void mark.offsetWidth;
        mark.dataset.still = "false";
      }
      mark.dataset.show = String(now !== undefined);
      last = now;
    };
    const size = new ResizeObserver(() => look(false));
    const seen = new WeakSet<Element>();
    const watch = () => {
      for (const child of box.children) {
        if (child !== mark && !seen.has(child)) size.observe(child);
        seen.add(child);
      }
    };
    const more = new MutationObserver(watch);
    more.observe(box, { childList: true });
    size.observe(box);
    watch();
    let side = untrack(direction);
    $effect(() => {
      on();
      if (side === direction()) return look(true);
      side = direction();
      // Another language can turn the whole row around, and no size changes with that.
      void tick().then(() => look(false));
    });
    return () => {
      size.disconnect();
      more.disconnect();
    };
  };
