import { tick } from "svelte";
import type { MailRow } from "$lib/api";
import { t } from "$lib/i18n";
import { notices } from "$lib/state/notices.svelte";
import { snoozeMail } from "$features/inbox/api";
import { box } from "$features/inbox/box.svelte";
import { movable } from "$features/inbox/menu";
import { rowOf } from "$features/inbox/open";
import { restoreTime } from "$features/inbox/restore";
import { whenInText, when } from "$features/schedule";

/** Only received mail comes back, and only from where nobody has thrown it away. */
export const fits = (mail: MailRow): boolean => movable(mail) && (mail.folder === "inbox" || mail.folder === "archive");

/** Asks for the time. Mail that waits already begins with the one it has. */
export function ask(mails: readonly MailRow[], from: HTMLElement | null): void {
  const [first] = mails;
  if (!first) return;
  when.ask(from ?? (mails.length === 1 ? rowOf(first.id) : null), {
    mode: "snooze",
    at: mails.every((mail) => mail.snoozed === first.snoozed) ? (first.snoozed ?? null) : null,
    // The question gives the keyboard back first. Then the list knows where to go on.
    answer: (at) => void (at !== null && tick().then(() => snooze(mails, at))),
  });
}

async function snooze(all: readonly MailRow[], until: number): Promise<void> {
  const mails = all.filter((mail) => mail.snoozed !== until);
  // Some of the chosen ones may not fit, such as sent mail. They are done with as well.
  box.pickNone();
  if (mails.length === 0) return;
  const ids = mails.map((mail) => mail.id);
  const change = box.change(mails, {
    text: t("snooze.back", { when: whenInText(until) }),
    act: () => snoozeMail(ids, until),
    undo: () => restoreTime(mails),
    patch: { snoozed: until },
  });
  await change.catch((error: unknown) => notices.fail(error));
}
