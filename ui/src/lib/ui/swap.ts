import { cubicOut } from "svelte/easing";
import type { TransitionConfig } from "svelte/transition";
import { still } from "./elastic";

/** Comes in where another thing goes: grows a little from the middle while it fades in. Only fades for less motion. */
export const swapIn = (_node: Element): TransitionConfig => ({
  duration: 220,
  easing: cubicOut,
  css: (t) => (still() ? `opacity: ${t}` : `opacity: ${t}; transform: scale(${0.82 + 0.18 * t}) rotate(${(1 - t) * -8}deg)`),
});

/** Goes while another thing comes in on the same place. */
export const swapOut = (_node: Element): TransitionConfig => ({
  duration: 160,
  css: (t) => `opacity: ${t}`,
});
