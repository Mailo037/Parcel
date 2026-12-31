import type { Attachment } from "svelte/attachments";

/** Something that follows a finger or the mouse along one line. */
export interface Drag {
  axis: "x" | "y";
  /** Asked once, when it is clear where the finger is going. `first` is where it came down. False leaves this touch to the page, which scrolls. */
  may?: (way: number, first: PointerEvent) => boolean;
  move: (way: number) => void;
  /** The finger let go. `speed` is in pixels per millisecond. When the system took the finger away, it is `lost` and everything goes back. */
  end: (way: number, speed: number, lost: boolean) => void;
}

/** Before this, a finger may still mean something else. A browser that is not stopped by then scrolls, and takes the finger away. */
const SLOP = 8;
/** A tap may slip this far, the browser still sends a click after it. With a mouse nothing moves before that: once it is held, its click goes astray. */
const SLIP = 10;
/** What was dragged would jump by the first step, but a quick thumb needs most of it. */
const TAKEN = 16;
/** The speed is that of the last moment, not of the whole way. */
const MOMENT = 80;
/** From this speed on, a short way is enough. */
export const FLICK = 0.4;

/**
 * One finger does one thing. Everything below it that could want it says so when the finger comes down, and the first
 * that takes it makes all others let go: a row to the side, the list down, or a long press.
 */
let press: Event | undefined;
let waiting = new Set<() => void>();
export function wants(event: Event, lose: () => void): void {
  if (event !== press) {
    press = event;
    waiting = new Set();
  }
  waiting.add(lose);
}
export function takes(lose: () => void): void {
  const others = waiting;
  waiting = new Set([lose]);
  for (const other of others) if (other !== lose) other();
}

/** A pull at something that does not go any further: it gives way, less and less, and never more than `most`. */
export const give = (way: number, most: number): number => (Math.sign(way) * most * Math.abs(way)) / (most + Math.abs(way));

/** Whether everything that scrolls between the finger and `el` is at its start, so that a pull is not meant for it. `end` asks for the other side. */
export function atEdge(event: Event, el: Element, end = false): boolean {
  for (let at = event.target as Element | null; at; at = at === el ? null : at.parentElement) {
    if (at.scrollHeight <= at.clientHeight + 1 || !/auto|scroll/.test(getComputedStyle(at).overflowY)) continue;
    if (end ? at.scrollTop + at.clientHeight < at.scrollHeight - 1 : at.scrollTop > 0) return false;
  }
  return true;
}

/** Lets an element be dragged. A long press, a tap and a finger that scrolls stay what they are. */
export function drags({ axis, may, move, end }: Drag): Attachment<HTMLElement> {
  const [main, cross] = axis === "x" ? (["clientX", "clientY"] as const) : (["clientY", "clientX"] as const);
  return (el) => {
    let finger: number | undefined;
    let moving = false;
    /** The finger came so far that letting go is no click any more. */
    let dragged = false;
    let first: PointerEvent;
    let start = 0;
    let steps: { at: number; time: number }[] = [];

    const stop = (way: number, speed: number, lost = false) => {
      finger = undefined;
      if (!moving) return;
      moving = false;
      end(way, speed, lost);
    };
    const lose = () => stop(0, 0, true);
    const down = (event: PointerEvent) => {
      if (!event.isPrimary) return;
      dragged = false;
      lose();
      if (event.button !== 0) return;
      finger = event.pointerId;
      first = event;
      start = event[main];
      wants(event, lose);
    };
    const step = (event: PointerEvent) => {
      dragged ||= Math.abs(event[main] - first[main]) > SLIP;
      // The one before stays in any case, so that there is a speed when steps are missing.
      steps = steps.filter(({ time }, index) => index === steps.length - 1 || event.timeStamp - time < MOMENT);
      steps.push({ at: event[main], time: event.timeStamp });
      move(event[main] - start);
    };
    const go = (event: PointerEvent) => {
      if (event.pointerId !== finger) return;
      // A mouse that let go somewhere else.
      if (event.pointerType === "mouse" && event.buttons === 0) return lose();
      if (!moving) {
        const way = event[main] - start;
        const aside = Math.abs(event[cross] - first[cross]);
        const mouse = event.pointerType === "mouse";
        if (mouse ? Math.hypot(way, aside) <= SLIP : Math.hypot(way, aside) < SLOP) return;
        if (aside >= Math.abs(way) || (may && !may(way, first))) {
          finger = undefined;
          return;
        }
        takes(lose);
        moving = true;
        start += Math.sign(way) * Math.min(Math.abs(way), TAKEN);
        steps = [{ at: first[main], time: first.timeStamp }];
        // It keeps the finger also outside of itself, and when the row below the finger goes away.
        el.setPointerCapture?.(event.pointerId);
      }
      step(event);
    };
    const up = (event: PointerEvent) => {
      if (event.pointerId !== finger) return;
      // A busy phone keeps the last steps to itself. Where the finger let go says how far it really came.
      if (moving && event[main] !== steps.at(-1)?.at) step(event);
      const [old, last] = [steps[0], steps.at(-1)];
      // A finger that rested at the end does not flick, however fast it was before. Neither does a tap that slipped.
      const rested = !dragged || !old || !last || last.time <= old.time || event.timeStamp - last.time > MOMENT;
      stop(event[main] - start, rested ? 0 : (last.at - old.at) / (last.time - old.time));
    };
    const cancel = (event: PointerEvent) => {
      if (event.pointerId === finger) lose();
    };
    /** The browser would scroll otherwise. It asks right after the step that was far enough. */
    const hold = (event: TouchEvent) => {
      if (moving && event.cancelable) event.preventDefault();
    };
    /** Letting go is not a click on what lies there. A click without a pointer comes from a keyboard. */
    const click = (event: MouseEvent) => {
      if (!dragged || event.detail === 0) return;
      dragged = false;
      event.preventDefault();
      event.stopPropagation();
    };
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", go);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", cancel);
    el.addEventListener("touchmove", hold, { passive: false });
    el.addEventListener("click", click, true);
    return () => {
      finger = undefined;
      moving = false;
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", go);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", cancel);
      el.removeEventListener("touchmove", hold);
      el.removeEventListener("click", click, true);
    };
  };
}
