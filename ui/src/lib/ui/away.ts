import { tick } from "svelte";
import type { Attachment } from "svelte/attachments";
import { drags, FLICK, type Drag } from "./drag";

export interface Away {
  axis: Drag["axis"];
  /** Where it goes: 1 to the right or down, -1 to the left or up. */
  sides: readonly (1 | -1)[];
  /** The transform of the open thing when it is this far away. */
  at: (way: string) => string;
  /** What gets lighter on the way: the dark ground behind a sheet, or the thing itself. */
  fades: () => HTMLElement;
  may?: (first: PointerEvent) => boolean;
  close: () => void;
}

/** This part of its size has to be on the way out, and never more than this. */
const PART = 0.35;
const FARTHEST = 160;
/** A flick on the spot is a tap that slipped. */
const SHORT = 12;
/** The longest time that something needs to slide out. */
const OUT = 280;

/** Lets something with `data-open` be pulled off the page. It follows the finger, and goes when it came far enough or with a flick. */
export function pullsAway({ axis, sides, at, fades, may, close }: Away): Attachment<HTMLElement> {
  return (el) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const free = () => {
      delete el.dataset.pulled;
      for (const { style } of [fades(), el]) for (const name of ["transition", "transform", "opacity"]) style.removeProperty(name);
    };
    const put = (way: string, part: number) => {
      el.style.transform = at(way);
      fades().style.opacity = String(1 - Math.min(1, part));
    };
    /** Never to a side where it cannot go. */
    const kept = (way: number) => (sides.some((side) => side === Math.sign(way)) ? way : 0);
    const size = () => (axis === "x" ? el.offsetWidth : el.offsetHeight);

    const off = drags({
      axis,
      may: (way, first) => kept(way) !== 0 && (may?.(first) ?? true),
      move(to) {
        clearTimeout(timer);
        el.dataset.pulled = "";
        // Everybody who wants less motion still has a finger that it has to follow.
        for (const { style } of [fades(), el]) style.setProperty("transition", "none", "important");
        const way = kept(to);
        put(`${way}px`, Math.abs(way) / size());
      },
      end(to, speed) {
        const way = kept(to);
        const side = Math.sign(way);
        const quick = speed * side;
        const goes = quick > FLICK ? Math.abs(way) > SHORT : quick > -FLICK && Math.abs(way) > Math.min(FARTHEST, size() * PART);
        free();
        if (!goes) return;
        put(`${side * 100}%`, 1);
        close();
        void tick().then(() => {
          // It may have a reason to stay.
          if (el.dataset.open === "true") free();
          else timer = setTimeout(free, OUT);
        });
      },
    })(el);
    return () => {
      clearTimeout(timer);
      off?.();
    };
  };
}
