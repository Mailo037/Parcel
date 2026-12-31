import { untrack } from "svelte";
import type { Attachment } from "svelte/attachments";

/** Something that hangs on a spring. Times are in milliseconds. */
interface Spring {
  /** How long one swing back and forth would take. */
  beat: number;
  /** How fast it comes to rest: 1 never swings over the goal, 0.4 swings for long. */
  calm: number;
}

/** The three springs of Parcel. `tokens.css` has them under the same names, a test compares both. */
export const SPRINGS = {
  /** Whole pages. They fill the screen, so there would be a hole behind them if they went over their goal. */
  glide: { beat: 270, calm: 1 },
  /** Sheets, lists and everything else with weight. */
  spring: { beat: 350, calm: 0.64 },
  /** Small things: marks, menus, switches, messages. */
  bounce: { beat: 320, calm: 0.5 },
} as const satisfies Record<string, Spring>;
export type SpringName = keyof typeof SPRINGS;

/** Where a spring is that was asked at time 0 to go from 0 to 1. */
function swing({ beat, calm }: Spring, time: number): number {
  const speed = ((2 * Math.PI) / beat) * time;
  if (calm >= 1) return 1 - Math.exp(-speed) * (1 + speed);
  const slow = Math.sqrt(1 - calm * calm);
  return 1 - Math.exp(-calm * speed) * (Math.cos(slow * speed) + (calm / slow) * Math.sin(slow * speed));
}

/** From here on the rest of the swing is too small to see. */
const SMALL = 0.004;
function rests(spring: Spring): number {
  let end = 1000;
  while (end > 0 && Math.abs(swing(spring, end) - 1) < SMALL) end -= 10;
  return end + 10;
}
const times: Record<SpringName, number> = {
  glide: rests(SPRINGS.glide),
  spring: rests(SPRINGS.spring),
  bounce: rests(SPRINGS.bounce),
};
/** How long it takes until it rests. */
export const lasts = (name: SpringName): number => times[name];

/** The spring as a function from 0 to 1, for the transitions of Svelte. */
export const ease =
  (name: SpringName) =>
  (part: number): number =>
    part >= 1 ? 1 : swing(SPRINGS[name], part * lasts(name));

/** The same for CSS. More points where the curve bends would not be seen. */
const POINTS = 32;
export function curve(name: SpringName): string {
  const points = Array.from({ length: POINTS + 1 }, (_, at) => Number(ease(name)(at / POINTS).toFixed(3)));
  return `linear(${points.join(", ")})`;
}

/** An older browser gets one swing over the goal, or none where nothing may swing. */
const OLD = "cubic-bezier(0.3, 1.3, 0.5, 1)";
const OLD_CALM = "cubic-bezier(0.22, 0.8, 0.3, 1)";
export const easing = (name: SpringName): string =>
  CSS.supports("transition-timing-function", "linear(0, 1)") ? curve(name) : name === "glide" ? OLD_CALM : OLD;

/** False where nothing is drawn, as in the tests. */
export const drawn = "animate" in Element.prototype;

/** Somebody asked their device for less motion. Things then only fade. */
export const still = (): boolean => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Which side something comes from: 1 is further on, -1 is back, 0 is neither. `x` counts in the direction of reading. */
export interface Way {
  x?: number;
  y?: number;
}
const FADE = 140;
/** What goes is gone before the new one can be read. */
const GONE = 110;
const LATE = 20;
const place = (el: Element, { x = 0, y = 0 }: Way, far: number) =>
  [x * far * (getComputedStyle(el).direction === "rtl" ? -1 : 1), y * far] as const;

/** One after the other, and only so many. Whoever waits longer thinks that Parcel is slow. */
const STEP = 10;
const MOST = 12;
/** The later ones have a longer way, as if they hung on the ones before them. */
const LONGER = 6;

/** The parts of something new come one after the other from the side where it lies. */
export const comes =
  (way: () => Way | null, { parts, far = 56 }: { parts: string; far?: number }): Attachment<HTMLElement> =>
  (el) => {
    const from = untrack(way);
    if (!drawn || !from) return;
    const calm = still();
    const [x, y] = place(el, from, 1);
    // Everything is measured before anything moves, or the browser would lay out the list again for each part.
    const end = el.clientHeight + el.scrollTop;
    const all = [...el.querySelectorAll<HTMLElement>(parts)].slice(0, MOST);
    // What lies below the window does not have to come.
    const seen = all.filter((part) => part.offsetTop <= end);
    const swings = easing("spring");
    seen.forEach((part, at) => {
      const delay = calm ? 0 : LATE + at * STEP;
      part.animate({ opacity: [0, 1] }, { duration: FADE, delay, fill: "backwards", easing: "ease-out" });
      if (calm) return;
      const long = far + at * LONGER;
      part.animate(
        { translate: [`${x * long}px ${y * long}px`, "0px 0px"] },
        { duration: lasts("spring"), delay, fill: "backwards", easing: swings },
      );
    });
  };

const opacity = (el: Element) => parseFloat(getComputedStyle(el).opacity || "1");

/** What was there goes to the other side, quickly, so that nobody has to read two things at once. No way at all: it is gone at once. */
export function leaves(el: HTMLElement, { way, far = 40 }: { way: () => Way | null; far?: number }) {
  const to = way();
  if (!drawn || !to) return { duration: 0 };
  const [x, y] = place(el, to, far);
  const moves = !still();
  // A slow answer has let it fade already. It must not come back for its way out.
  const seen = opacity(el) * opacity(el.parentElement!);
  return {
    duration: GONE,
    easing: (part: number) => part * (2 - part),
    css: (part: number) => `opacity: ${part * seen};${moves ? ` translate: ${-x * (1 - part)}px ${-y * (1 - part)}px` : ""}`,
  };
}

/** The same for a single thing, such as a title. */
export function arrives(el: HTMLElement, { way, far = 24 }: { way: () => Way | null; far?: number }) {
  const from = way();
  if (!drawn || !from) return { duration: 0 };
  const [x, y] = place(el, from, far);
  const calm = still();
  const duration = calm ? FADE : lasts("spring");
  return {
    duration,
    easing: calm ? undefined : ease("spring"),
    css: (_: number, rest: number) =>
      calm ? `opacity: ${1 - rest}` : `opacity: ${Math.min(1, 1.6 * (1 - rest))}; translate: ${x * rest}px ${y * rest}px`,
  };
}

/** A row that comes into a list which is there already. The rows below it make room. */
export function unfolds(el: HTMLElement, { on }: { on: boolean }) {
  if (!on || !drawn) return { duration: 0 };
  const height = el.offsetHeight;
  const calm = still();
  return {
    duration: calm ? FADE : lasts("spring"),
    easing: calm ? undefined : ease("spring"),
    // Only as much of it can be seen as the row below leaves free.
    css: (part: number, rest: number) =>
      `opacity: ${Math.min(1, part)};${calm ? "" : ` margin-block-end: ${-height * rest}px; clip-path: inset(0 0 ${Math.max(0, rest) * 100}%)`}`,
  };
}
