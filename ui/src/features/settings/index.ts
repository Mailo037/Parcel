import "./settings.css";
import type { Feature } from "$lib/feature";
import { canFeel } from "$lib/feel";
import { language, languages, t } from "$lib/i18n";
import { chosenLanguage } from "$lib/i18n/language.svelte";
import { prefs } from "$lib/state/prefs.svelte";
import { settings as place } from "$lib/state/settings.svelte";
import AppearancePage from "./AppearancePage.svelte";
import LanguagePage from "./LanguagePage.svelte";
import { THEMES, VIEWS } from "./looks";
import SettingsButton from "./SettingsButton.svelte";
import SettingsSheet from "./SettingsSheet.svelte";

const looks = (): string =>
  [THEMES.find(({ id }) => id === prefs.theme)!, VIEWS.find(({ id }) => id === prefs.density)!].map(({ name }) => t(name)).join(", ");
/** The names on the page of the appearance. Touch is there only where it can be felt. */
const looked = (): string[] => [
  t("settings.theme"),
  ...THEMES.map(({ name }) => t(name)),
  t("view.name"),
  ...VIEWS.map(({ name }) => t(name)),
  t("settings.colors"),
  t("settings.colors_on"),
  ...(canFeel() ? [t("settings.feel"), t("settings.feel_on")] : []),
];
const speaks = (): string =>
  chosenLanguage() ? (languages.find(({ code }) => code === language())?.name ?? language()) : t("settings.language_system");

export const settings: Feature = {
  id: "settings",
  Layers: SettingsSheet,
  PhoneHead: SettingsButton,
  extras: [{ id: "settings", name: "settings.title", icon: "gear", act: () => place.show() }],
  settings: [
    { id: "appearance", name: "settings.appearance", icon: "sun", order: 10, value: looks, finds: looked, Body: AppearancePage },
    {
      id: "language",
      name: "settings.language",
      icon: "globe",
      order: 20,
      value: speaks,
      finds: () => [t("settings.language_system"), ...languages.map(({ name }) => name)],
      own: true,
      Body: LanguagePage,
    },
  ],
};
