import { recast } from "$lib/ui/recast";

export type Theme = "system" | "light" | "dark";
export type Density = "spacious" | "compact";

interface Prefs {
  theme: Theme;
  density: Density;
  /** The sidebar of the desktop is open. Otherwise only its icons show. */
  sidebar: boolean;
}

const STORE = "parcel.view";
const defaults: Prefs = { theme: "system", density: "spacious", sidebar: true };

function load(): Prefs {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE) ?? "{}") as Partial<Prefs>;
    return {
      theme: saved.theme === "light" || saved.theme === "dark" ? saved.theme : defaults.theme,
      density: saved.density === "compact" ? "compact" : defaults.density,
      sidebar: saved.sidebar ?? defaults.sidebar,
    };
  } catch {
    return { ...defaults };
  }
}

/** How Parcel looks on this device. Change it with `setPrefs`, then it is remembered. */
export const prefs: Prefs = $state(load());

export function setPrefs(change: Partial<Prefs>): void {
  recast(() => Object.assign(prefs, change));
  try {
    localStorage.setItem(STORE, JSON.stringify({ ...prefs, ...change }));
  } catch {
    // Private windows may refuse to store anything.
  }
}
