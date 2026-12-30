import "./settings.css";
import type { Feature } from "$lib/feature";
import SettingsSheet from "./SettingsSheet.svelte";
import { settingsSheet } from "./sheet.svelte";

export const settings: Feature = {
  id: "settings",
  Layers: SettingsSheet,
  extras: [{ id: "settings", name: "settings.title", icon: "gear", act: () => (settingsSheet.open = true) }],
};
