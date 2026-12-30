import type { Extra, Feature, Folder, Page } from "$lib/feature";
import { compose } from "./compose";
import { inbox } from "./inbox";
import { mailboxes } from "./mailboxes";
import { schedule } from "./schedule";
import { settings } from "./settings";

/** The only place that knows all features. Add or remove one here, nothing else has to change. */
export const features: Feature[] = [inbox, compose, schedule, mailboxes, settings];

export const folders: Folder[] = features.flatMap((feature) => feature.folders ?? []).sort((a, b) => a.order - b.order);
export const pages: Page[] = features.flatMap((feature) => feature.pages ?? []).sort((a, b) => a.order - b.order);
export const extras: Extra[] = features.flatMap((feature) => feature.extras ?? []);
export const main = features.find((feature) => feature.main)?.main;
export const folder = (id: string): Folder => folders.find((entry) => entry.id === id) ?? folders[0]!;
