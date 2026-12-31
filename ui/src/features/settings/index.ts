import "./settings.css";
import type { Feature } from "$lib/feature";
import { language, languages, t } from "$lib/i18n";
import { chosenLanguage } from "$lib/i18n/language.svelte";
import { prefs } from "$lib/state/prefs.svelte";
import { settings as place } from "$lib/state/settings.svelte";
import AppearancePage from "./AppearancePage.svelte";
import LanguagePage from "./LanguagePage.svelte";
import { THEMES, VIEWS } from "./looks";
import SettingsSheet from "./SettingsSheet.svelte";

const looks = (): string =>
  [THEMES.find(({ id }) => id === prefs.theme)!, VIEWS.find(({ id }) => id === prefs.density)!].map(({ name }) => t(name)).join(", ");
const speaks = (): string =>
  chosenLanguage() ? (languages.find(({ code }) => code === language())?.name ?? language()) : t("settings.language_system");

export const settings: Feature = {
  id: "settings",
  Layers: SettingsSheet,
  extras: [{ id: "settings", name: "settings.title", icon: "gear", act: () => place.show() }],
  settings: [
    { id: "appearance", name: "settings.appearance", icon: "sun", order: 10, value: looks, Body: AppearancePage },
    { id: "language", name: "settings.language", icon: "globe", order: 20, value: speaks, own: true, Body: LanguagePage },
  ],
};
