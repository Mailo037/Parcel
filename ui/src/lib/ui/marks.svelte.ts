import { tick, untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import { direction } from "$lib/i18n";
import { drawn, ease, lasts, still } from "./elastic";

/** The four edges of a mark, inside of the box that it belongs to. */
export interface Edges {
  left: number;
  right: number;
  top: number;
  bottom: number;
}
const OPEN: Edges = { left: -Infinity, right: Infinity, top: -Infinity, bottom: Infinity };

/** On a long way a light spring would swing too far over the goal. */
const HOP = 130;
const LONG = 420;
/** The edge behind starts so much later, in milliseconds. */
const BEHIND = 50;
/** A mark that comes to a finger. */
const CATCH = 120;
/** Between two pictures on the screen the mark goes straight on. */
const FRAME = 16;
/** Whoever chooses the next thing sooner than this goes through all of them, and a mark that swings would fall behind. */
const QUICK = 150;

/** Marks that are on their way, and where they are after so many milliseconds. */
const running = new WeakMap<HTMLElement, { play: Animation; corners: Animation; at: (time: number) => Edges }>();
const goals = new WeakMap<HTMLElement, Edges>();

/** `swings` goes on a spring, `follows` comes quickly to a finger, and `jumps` is there at once. */
export type Going = "swings" | "follows" | "jumps";

/**
 * Puts a mark somewhere. The edge that goes ahead starts first, so the mark stretches on its way. At the `walls` it is
 * squeezed and does not go through. It is laid out at its goal at once, and only its picture travels: that goes on
 * smoothly while the app is busy with the new list, also on a slow phone.
 */
export function puts(mark: HTMLElement, to: Edges, how: Going = "swings", walls: Edges = OPEN): void {
  const run = running.get(mark);
  const from = run ? run.at(Number(run.play.currentTime ?? 0)) : goals.get(mark);
  run?.play.cancel();
  run?.corners.cancel();
  running.delete(mark);
  goals.set(mark, to);
  mark.style.setProperty("--ml", `${to.left}px`);
  mark.style.setProperty("--mr", `${to.right}px`);
  mark.style.setProperty("--mt", `${to.top}px`);
  mark.style.setProperty("--mb", `${to.bottom}px`);
  if (!from || how === "jumps" || !drawn || still()) return;

  const way = to.left - from.left + to.top - from.top;
  const far = Math.abs(way);
  const spring = far < HOP ? "bounce" : far < LONG ? "spring" : "glide";
  const swings = how === "swings";
  const moves = swings ? ease(spring) : (part: number) => 1 - (1 - part) ** 3;
  const takes = swings ? lasts(spring) : CATCH;
  const later = swings ? BEHIND : 0;
  const edge = (name: keyof Edges, time: number, ahead: boolean) =>
    from[name] + (to[name] - from[name]) * moves(Math.min(1, Math.max(0, time - (ahead ? 0 : later)) / takes));
  const at = (time: number): Edges => ({
    left: Math.max(walls.left, edge("left", time, way < 0)),
    right: Math.min(walls.right, edge("right", time, way >= 0)),
    top: Math.max(walls.top, edge("top", time, way < 0)),
    bottom: Math.min(walls.bottom, edge("bottom", time, way >= 0)),
  });
  const [width, height] = [to.right - to.left || 1, to.bottom - to.top || 1];
  const all = takes + later;
  const steps = Math.ceil(all / FRAME);
  const film = Array.from({ length: steps + 1 }, (_, step) => {
    const now = at((step / steps) * all);
    return { now, wide: (now.right - now.left || 1) / width, high: (now.bottom - now.top || 1) / height };
  });
  const play = mark.animate(
    film.map(({ now, wide, high }) => ({
      transform: `translate(${now.left - to.left}px, ${now.top - to.top}px) scale(${wide}, ${high})`,
    })),
    all,
  );
  // The corners stay round while it is stretched. Together with the rest they would make it wait for a busy app.
  const round = parseFloat(getComputedStyle(mark).borderTopLeftRadius) || 0;
  const corners = mark.animate(
    film.map(({ wide, high }) => ({ borderRadius: `${round / wide}px / ${round / high}px` })),
    all,
  );
  running.set(mark, { play, corners, at });
  play.onfinish = () => running.delete(mark);
}

function edges(el: HTMLElement, box: HTMLElement): Edges {
  let [left, top] = [0, 0];
  for (let at: HTMLElement | null = el; at && at !== box; at = at.offsetParent as HTMLElement | null) {
    left += at.offsetLeft;
    top += at.offsetTop;
  }
  return { left, right: left + el.offsetWidth, top, bottom: top + el.offsetHeight };
}

/** Where a row of things starts and ends. It can be longer than its box. */
export function ends(things: HTMLElement[], box: HTMLElement): Edges {
  const [first, last] = [edges(things[0]!, box), edges(things.at(-1)!, box)];
  return {
    // Some languages begin on the right.
    left: Math.min(first.left, last.left),
    right: Math.max(first.right, last.right),
    top: first.top,
    bottom: last.bottom,
  };
}

/** One for each box that shows. */
const looks = new Set<(glides: boolean) => void>();
/** Every mark is at once where its thing is now. For somebody who changed the layout and measures it right away. */
export function relook(): void {
  for (const look of looks) look(false);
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
    let chosen = -Infinity;
    const look = (glides: boolean) => {
      const on = box.querySelector<HTMLElement>(selector);
      const now = on?.offsetWidth ? edges(on, box) : undefined;
      if (now && last && (Object.keys(now) as (keyof Edges)[]).every((edge) => now[edge] === last![edge])) return;
      // From nowhere there is no way to show.
      const goes = glides && last !== undefined;
      const quick = performance.now() - chosen < QUICK;
      if (goes) chosen = performance.now();
      if (now) puts(mark, now, goes && !quick ? "swings" : "jumps", ends([...box.children].slice(1) as HTMLElement[], box));
      mark.dataset.show = String(now !== undefined);
      last = now;
    };
    looks.add(look);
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
      looks.delete(look);
      size.disconnect();
      more.disconnect();
    };
  };
