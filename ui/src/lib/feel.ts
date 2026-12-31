import { host, type Feel } from "$lib/api";
import { prefs } from "$lib/state/prefs.svelte";

export type { Feel };

/** For a browser on a phone, which knows only how long to vibrate. The app asks Android, which knows better. */
const BUZZ: Record<Feel, number | number[]> = {
  tap: 4,
  tick: 5,
  snap: 10,
  release: 5,
  hold: 14,
  on: 8,
  off: 6,
  done: [8, 60, 12],
  wrong: [14, 50, 14, 50, 14],
};
/** Light touches closer than this would blur into one hum. */
const APART = 35;
const LIGHT: readonly Feel[] = ["tap", "tick", "release"];
const finger = typeof matchMedia === "function" ? matchMedia("(pointer: coarse)") : undefined;

let last = -Infinity;

const phone = () => {
  try {
    return host().phone;
  } catch {
    return undefined;
  }
};

/** Whether this device can answer a touch at all. Only then is there a switch for it. */
export const canFeel = (): boolean => phone() !== undefined || (finger?.matches === true && "vibrate" in navigator);

/** A short touch of the phone that says what just happened. Nothing when the person turned it off. */
export function feel(kind: Feel): void {
  if (!prefs.feel) return;
  const now = performance.now();
  if (LIGHT.includes(kind) && now - last < APART) return;
  last = now;
  const device = phone();
  if (device) device.feel(kind);
  else if (finger?.matches) navigator.vibrate?.(BUZZ[kind]);
}

const PRESSABLE = "button, a[href], summary, [role=button], [role=tab], [role=menuitem], [role=menuitemradio], [role=option]";

/**
 * Every button answers a finger with a tap, a switch with on or off, a new choice with a tick. A click that a drag or a
 * long press swallows gives nothing. Call it once; it returns the way to stop.
 */
export function feelTaps(root: Document = document): () => void {
  let pending: { el: HTMLElement; checked: string | null } | null = null;
  // The state before the click: afterwards the page may already have changed it.
  const before = (event: MouseEvent) => {
    pending = null;
    if ((event as PointerEvent).pointerType !== "touch") return;
    const el = (event.target as Element | null)?.closest?.<HTMLElement>(PRESSABLE);
    if (!el || el.matches(":disabled, [aria-disabled=true]")) return;
    pending = { el, checked: el.getAttribute("aria-checked") };
  };
  const after = (event: MouseEvent) => {
    const now = pending;
    pending = null;
    if (!now || event.defaultPrevented) return;
    const role = now.el.getAttribute("role");
    if (role === "switch") feel(now.checked === "true" ? "off" : "on");
    else if (role === "radio" || role === "menuitemradio") {
      if (now.checked !== "true") feel("tick");
    } else feel("tap");
  };
  root.addEventListener("click", before, true);
  root.addEventListener("click", after);
  return () => {
    root.removeEventListener("click", before, true);
    root.removeEventListener("click", after);
  };
}
