import type { Extra, Feature, Folder, Gate, Page, SettingsPage } from "$lib/feature";
import { mailboxes as connected } from "$lib/state/mailboxes.svelte";
import { place } from "$lib/state/place.svelte";
import { about } from "./about";
import { code } from "./codes";
import { compose } from "./compose";
import { inbox } from "./inbox";
import { login } from "./login";
import { mailboxes } from "./mailboxes";
import { phone } from "./phone";
import { schedule } from "./schedule";
import { search } from "./search";
import { settings } from "./settings";
import { snooze } from "./snooze";

/** The only place that knows all features. Add or remove one here, nothing else has to change. */
export const features: Feature[] = [code, inbox, search, compose, schedule, snooze, mailboxes, phone, settings, about, login];

export const folders: Folder[] = features.flatMap((feature) => feature.folders ?? []).sort((a, b) => a.order - b.order);
export const pages: Page[] = features.flatMap((feature) => feature.pages ?? []).sort((a, b) => a.order - b.order);
export const settingsPages: SettingsPage[] = features.flatMap((feature) => feature.settings ?? []).sort((a, b) => a.order - b.order);
export const extras: Extra[] = features.flatMap((feature) => feature.extras ?? []);
export const main = features.find((feature) => feature.main)?.main;
/** The folders that are of use right now, and the one that is open in any case. */
export const shownFolders = (account: string | null): Folder[] =>
  folders.filter((entry) => !entry.hidden?.(account) || place.folder === entry.id);
export const folder = (id: string): Folder => folders.find((entry) => entry.id === id) ?? folders[0]!;

place.order = {
  folders: () => folders.map(({ id }) => id),
  pages: () => pages.map(({ id }) => id),
  accounts: () => connected.all.map(({ id }) => id),
};

/** The page that comes before everything else, if a feature has one right now. */
export async function gate(): Promise<Gate | null> {
  for (const feature of features) {
    const page = await feature.gate?.();
    if (page) return page;
  }
  return null;
}
