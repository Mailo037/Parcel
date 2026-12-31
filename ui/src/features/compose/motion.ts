import { cubicOut } from "svelte/easing";
import { prefersReducedMotion } from "svelte/motion";
import { slide, type TransitionConfig } from "svelte/transition";

/** Folds something in or out that comes and goes, as `.unf` does for things that stay. */
export const fold = (el: Element): TransitionConfig => slide(el, { duration: prefersReducedMotion.current ? 0 : 240, easing: cubicOut });
