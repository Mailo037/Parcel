import { tick } from "svelte";
import type { Attachment } from "svelte/attachments";
import { feel } from "$lib/feel";
import { drags, FLICK, type Drag } from "./drag";

export interface Away {
  axis: Drag["axis"];
  /** Where it goes: 1 to the right or down, -1 to the left or up. */
  sides: readonly (1 | -1)[];
  /** What gets lighter on the way: the dark ground behind a sheet, for example. Without it, the thing itself. */
  fades?: () => HTMLElement;
  may?: (first: PointerEvent) => boolean;
  /** True while the finger has it. */
  held?: (on: boolean) => void;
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
export function pullsAway({ axis, sides, fades, may, held, close }: Away): Attachment<HTMLElement> {
  return (el) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let ground: HTMLElement = el;
    /** `new` until the first step, `over` when it closed in the hand. */
    let hand: "new" | "holds" | "over" = "over";
    /** Where it lies without a finger. The styles know that, and it may still be sliding in. */
    let rest = "";
    /** Letting go now would close it. */
    let far = false;
    const free = () => {
      clearTimeout(timer);
      delete el.dataset.pulled;
      for (const { style } of [ground, el]) for (const name of ["transition", "transform", "opacity"]) style.removeProperty(name);
    };
    const put = (way: string, part: number) => {
      el.style.transform = `translate${axis.toUpperCase()}(${way}) ${rest}`.trim();
      ground.style.opacity = String(1 - Math.min(1, part));
    };
    const size = () => (axis === "x" ? el.offsetWidth : el.offsetHeight);
    /** Never to a side where it cannot go. */
    const kept = (way: number) => (sides.some((side) => side === Math.sign(way)) ? way : 0);

    // Its time is over, or somebody else closed it. It goes from where it is.
    const closed = new MutationObserver(() => {
      if (el.dataset.open !== "true") letGo();
    });
    const letGo = () => {
      if (hand !== "holds") return false;
      hand = "over";
      closed.disconnect();
      free();
      held?.(false);
      return true;
    };

    const off = drags({
      axis,
      may(way, first) {
        hand = "new";
        return el.dataset.open === "true" && kept(way) !== 0 && (may?.(first) ?? true);
      },
      move(to) {
        if (hand === "new") {
          clearTimeout(timer);
          const now = getComputedStyle(el).transform;
          rest = now === "none" ? "" : now;
          ground = fades?.() ?? el;
          hand = "holds";
          el.dataset.pulled = "";
          // Who wants less motion still has a finger that it has to follow.
          for (const { style } of [ground, el]) style.setProperty("transition", "none", "important");
          closed.observe(el, { attributeFilter: ["data-open"] });
          held?.(true);
          far = false;
        }
        if (hand !== "holds") return;
        const way = kept(to);
        put(`${way}px`, Math.abs(way) / size());
        const now = Math.abs(way) > Math.min(FARTHEST, size() * PART);
        if (now !== far) feel(now ? "snap" : "release");
        far = now;
      },
      end(to, speed) {
        if (!letGo()) return;
        const way = kept(to);
        const side = Math.sign(way);
        const quick = speed * side;
        const goes = quick > FLICK ? Math.abs(way) > SHORT : quick > -FLICK && Math.abs(way) > Math.min(FARTHEST, size() * PART);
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
      off?.();
      // What was pulled can outlive this, for example when the phone is turned.
      letGo();
      free();
    };
  };
}
