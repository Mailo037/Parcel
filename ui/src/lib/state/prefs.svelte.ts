import { recast } from "$lib/ui/recast";

export type Theme = "system" | "light" | "dark";
export type Density = "spacious" | "compact";
/** What happens to a mail that is pulled aside on the phone. `features/inbox/swipes.ts` knows the choices, a feature can bring its own. */
export type SwipeChoice = string;

interface Prefs {
  theme: Theme;
  density: Density;
  /** The sidebar of the desktop is open. Otherwise only its icons show. */
  sidebar: boolean;
  swipeRight: SwipeChoice;
  swipeLeft: SwipeChoice;
  /** The phone answers a touch with a short vibration. */
  feel: boolean;
  /** Stamps and paper show the colour of their mailbox instead of the colour of their picture. */
  colors: boolean;
  /** Pictures from the web load by themselves, except in spam. */
  pictures: boolean;
}

const STORE = "parcel.view";
const defaults: Prefs = {
  theme: "system",
  density: "spacious",
  sidebar: true,
  swipeRight: "archive",
  swipeLeft: "delete",
  feel: true,
  colors: true,
  pictures: false,
};
const swipe = (saved: unknown, other: SwipeChoice) => (typeof saved === "string" && saved ? saved : other);

function load(): Prefs {
  try {
    const saved = JSON.parse(localStorage.getItem(STORE) ?? "{}") as Partial<Prefs>;
    return {
      theme: saved.theme === "light" || saved.theme === "dark" ? saved.theme : defaults.theme,
      density: saved.density === "compact" ? "compact" : defaults.density,
      sidebar: saved.sidebar ?? defaults.sidebar,
      swipeRight: swipe(saved.swipeRight, defaults.swipeRight),
      swipeLeft: swipe(saved.swipeLeft, defaults.swipeLeft),
      feel: saved.feel ?? defaults.feel,
      colors: saved.colors ?? defaults.colors,
      pictures: saved.pictures === true,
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
