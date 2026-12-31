import "./snooze.css";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { prefs } from "$lib/state/prefs.svelte";
import { box } from "$features/inbox/box.svelte";
import { waits } from "$features/inbox/rows";
import { whenInText } from "$features/schedule";
import { ask, fits } from "./actions";
import BackLine from "./BackLine.svelte";
import { next } from "./next.svelte";
import NextLoader from "./NextLoader.svelte";

/** Below the title on the phone. */
function status(account: string | null): string {
  const n = mailboxes.total("snoozed", account);
  const at = next.of(account);
  if (n === 0) return t("empty.snoozed");
  if (at === undefined || prefs.density === "compact") return t("snooze.waiting", { n });
  return t("snooze.next_returns", { when: whenInText(at, box.now) });
}

/** Mail goes out of sight and comes back to the top of the inbox at its time. The list of its folder is the one of the inbox feature. */
export const snooze: Feature = {
  id: "snooze",
  Layers: NextLoader,
  MailTop: BackLine,
  folders: [
    {
      id: "snoozed",
      name: "folder.snoozed",
      icon: "clock",
      order: 40,
      tab: true,
      count: (account) => mailboxes.total("snoozed", account),
      empty: "empty.snoozed",
      status,
    },
  ],
  mailActions: [
    {
      id: "snooze",
      icon: "clock",
      name: (mails) => (mails.length > 0 && mails.every(waits) ? t("snooze.longer") : t("snooze.snooze")),
      fits,
      act: ask,
      key: "z",
    },
  ],
};
