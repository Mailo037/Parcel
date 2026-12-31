import type { Key } from "$lib/i18n";
import type { Density, Theme } from "$lib/state/prefs.svelte";

export const THEMES: { id: Theme; name: Key }[] = [
  { id: "system", name: "settings.theme_system" },
  { id: "light", name: "settings.theme_light" },
  { id: "dark", name: "settings.theme_dark" },
];
export const VIEWS: { id: Density; name: Key }[] = [
  { id: "spacious", name: "view.spacious" },
  { id: "compact", name: "view.compact" },
];
