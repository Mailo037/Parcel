import { prefs, setPrefs } from "./prefs.svelte";
import { screen } from "./screen.svelte";

/** In a small window the sidebar starts folded. Opening it there is not remembered. */
class Sidebar {
  #openWhenNarrow = $state(false);

  readonly open = $derived(screen.narrow ? this.#openWhenNarrow : prefs.sidebar);

  toggle = (): void => {
    if (screen.narrow) this.#openWhenNarrow = !this.#openWhenNarrow;
    else setPrefs({ sidebar: !prefs.sidebar });
  };
}

export const sidebar = new Sidebar();
