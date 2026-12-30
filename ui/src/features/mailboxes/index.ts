import "./mailboxes.css";
import type { Account } from "$lib/api";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import type { MenuGroups } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { features } from "$features";
import { removeAccount } from "./api";
import { sheets } from "./sheets.svelte";
import Sheets from "./Sheets.svelte";
import MailboxPage from "./MailboxPage.svelte";

/** Opens the sheet that connects a mailbox, with a provider picked already if there is one. */
export const addMailbox = (provider?: string): void => sheets.add(provider);

export function confirmRemove(account: Account): void {
  notices.ask({
    title: t("mailboxes.remove_title", { name: account.name }),
    text: t("mailboxes.remove_text"),
    yes: t("common.remove"),
    act: () => {
      void removeAccount(account.id)
        .then(() => {
          if (place.account === account.id) place.only(null);
          notices.say(t("mailboxes.removed"));
        })
        .catch((error: unknown) => notices.fail(error));
    },
  });
}

/** Right click, long press and the three dots of a mailbox show these. */
export const accountMenu = (account: Account): MenuGroups => [
  [
    {
      text: t("mailboxes.show_only"),
      icon: "filter",
      act: () => {
        place.only(account.id);
        place.go("inbox");
      },
    },
    ...features.flatMap((feature) => feature.accountMenu?.(account) ?? []),
    { text: t("mailboxes.edit"), icon: "pen", act: () => sheets.edit(account.id) },
  ],
  [{ text: t("mailboxes.remove"), icon: "bin", danger: true, act: () => confirmRemove(account) }],
];

export const mailboxes: Feature = {
  id: "mailboxes",
  Layers: Sheets,
  pages: [{ id: "mailboxes", name: "mailboxes.title", icon: "all", order: 100, Body: MailboxPage }],
};
