import "./about.css";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import AboutPage from "./AboutPage.svelte";
import { updates } from "./updates.svelte";

/** What the phone lists beside the page: the version, or that a new one is there. */
function value(): string {
  const now = updates.now;
  if (!now) return "";
  if (now.phase.kind === "ready") return t("about.ready_short");
  if (now.newer && now.supported) return t("about.available_short");
  return t("about.version", { version: now.version });
}

/** What the search of the settings finds on the page. Where Parcel cannot update itself, it has no buttons for it. */
const finds = (): string[] => [
  t("about.updates"),
  ...(updates.now?.supported ? [t("about.check"), t("about.auto")] : []),
  t("about.more"),
  t("about.source"),
];

/** The version of Parcel, and new versions: looking for them, fetching them and installing them in the app. */
export const about: Feature = {
  id: "about",
  start: () => updates.start(),
  settings: [{ id: "about", name: "about.title", icon: "info", order: 100, value, finds, Body: AboutPage }],
};
