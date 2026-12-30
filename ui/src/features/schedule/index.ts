import type { Feature } from "$lib/feature";

export { when } from "./when.svelte";

/** "today, 14:00" for the middle of a sentence. */
export const whenInText = (at: number): string => String(at);

/** "Today, 14:00" for a label of its own. */
export const whenLabel = (at: number): string => String(at);

export const schedule: Feature = { id: "schedule" };
