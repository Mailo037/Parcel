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

/** Before this, a finger may still mean something else. A page that could scroll cannot wait that long. */
const SLOP = { x: 10, y: 3 };
/** What was dragged would jump by the first step, but a quick thumb needs most of it. */
const TAKEN = 16;
/** The speed is that of the last moment, not of the whole way. */
const MOMENT = 80;
/** From this speed on, a short way is enough. */
export const FLICK = 0.4;

/** There is one finger that matters. What it drags keeps it until it lets go. */
let busy: Element | undefined;
/** A long press asks this, because the finger may rest while it drags something. */
export const dragging = (): boolean => busy !== undefined;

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
    let dragged = false;
    let first: PointerEvent;
    let start = 0;
    let steps: { at: number; time: number }[] = [];

    const stop = (way: number, speed: number, lost = false) => {
      finger = undefined;
      if (!moving) return;
      moving = false;
      busy = undefined;
      end(way, speed, lost);
    };
    const down = (event: PointerEvent) => {
      dragged = false;
      if (!event.isPrimary || event.button !== 0) return;
      stop(0, 0, true);
      finger = event.pointerId;
      first = event;
      start = event[main];
    };
    const go = (event: PointerEvent) => {
      if (event.pointerId !== finger) return;
      // A mouse that let go somewhere else.
      if (event.pointerType === "mouse" && event.buttons === 0) return stop(0, 0, true);
      const way = event[main] - start;
      if (!moving) {
        const aside = Math.abs(event[cross] - first[cross]);
        const far = Math.max(Math.abs(way), aside);
        if (busy || (aside >= Math.abs(way) && far > SLOP[axis])) finger = undefined;
        if (finger === undefined || Math.abs(way) < SLOP[axis] || aside >= Math.abs(way)) return;
        if (may && !may(way, first)) {
          finger = undefined;
          return;
        }
        moving = dragged = true;
        busy = el;
        start += Math.sign(way) * Math.min(Math.abs(way), TAKEN);
        steps = [{ at: first[main], time: first.timeStamp }];
        // It keeps the finger also outside of itself, and when the row below the finger goes away.
        el.setPointerCapture?.(event.pointerId);
      }
      steps = [...steps.filter(({ time }) => event.timeStamp - time < MOMENT), { at: event[main], time: event.timeStamp }];
      move(event[main] - start);
    };
    const up = (event: PointerEvent) => {
      if (event.pointerId !== finger) return;
      const [old, last] = [steps[0], steps.at(-1)];
      // A finger that rested at the end does not flick, however fast it was before.
      const rested = !old || !last || last.time <= old.time || event.timeStamp - last.time > MOMENT;
      stop(event[main] - start, rested ? 0 : (last.at - old.at) / (last.time - old.time));
    };
    const cancel = (event: PointerEvent) => {
      if (event.pointerId === finger) stop(0, 0, true);
    };
    /** The browser would scroll otherwise, and take the finger away. */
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
      if (moving) busy = undefined;
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", go);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", cancel);
      el.removeEventListener("touchmove", hold);
      el.removeEventListener("click", click, true);
    };
  };
}
