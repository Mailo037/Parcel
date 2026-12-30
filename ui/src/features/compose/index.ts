import type { MailRow, StartDraft } from "$lib/api";
import type { Feature } from "$lib/feature";

/** Opens the window for a new mail. */
export function write(_start: StartDraft = {}): void {}

/** Goes on writing a mail that is known already. `at` is the time it was planned for, or null. */
export function resume(_id: number, _at: number | null): void {}

/** Opens a mail from the drafts folder. */
export function goOn(_mail: MailRow): void {}

export const compose: Feature = { id: "compose" };
