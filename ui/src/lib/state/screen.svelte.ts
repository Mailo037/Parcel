import { prefs } from "./prefs.svelte";

/** Below this width the phone layout is used, whatever the device is. */
export const PHONE_WIDTH = 760;
const NARROW_WIDTH = 1040;

class Screen {
  width = $state(window.innerWidth);
  #dark = $state(matchMedia("(prefers-color-scheme: dark)").matches);

  readonly phone = $derived(this.width < PHONE_WIDTH);
  /** A small desktop window. The sidebar starts folded. */
  readonly narrow = $derived(!this.phone && this.width < NARROW_WIDTH);
  readonly theme = $derived(prefs.theme === "system" ? (this.#dark ? "dark" : "light") : prefs.theme);

  /** A page with a light top sets this while it covers the phone, so that the clock above it stays readable. */
  lightTop = $state(false);

  constructor() {
    addEventListener("resize", () => (this.width = window.innerWidth));
    matchMedia("(prefers-color-scheme: dark)").addEventListener("change", (event) => (this.#dark = event.matches));
  }
}

export const screen = new Screen();
