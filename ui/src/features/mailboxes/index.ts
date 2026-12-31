import "./mailboxes.css";
import type { Account } from "$lib/api";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import { mailboxes as connected } from "$lib/state/mailboxes.svelte";
import type { MenuGroups } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { settings } from "$lib/state/settings.svelte";
import { features } from "$features";
import { removeAccount } from "./api";
import { connect } from "./connect.svelte";
import ConnectSheet from "./ConnectSheet.svelte";
import EditPage from "./EditPage.svelte";
import { edit } from "./editing.svelte";
import MailboxPage from "./MailboxPage.svelte";
import MailboxSettings from "./MailboxSettings.svelte";

/** Opens the sheet that connects a mailbox, with a provider picked already if there is one. */
export const addMailbox = (provider?: string): void => connect.add(provider);
/** Opens the settings at this mailbox. */
export const editMailbox = (id: string): void => {
  if (edit.load(id)) settings.show("mailboxes", { name: "mailboxes.edit", Body: EditPage });
};
/** Opens the same way in again for a mailbox that is connected already. */
export const signIn = (account: Account): void => connect.signInAgain(account);

/** Only the person can help this mailbox. Without a connection Parcel tries again by itself. */
export const inTrouble = (account: Account): boolean => account.state.kind === "sign_in_needed" || account.state.kind === "failed";
export const troubleText = ({ name, state }: Account): string =>
  t(state.kind === "sign_in_needed" ? "mailboxes.trouble_sign_in" : "mailboxes.trouble_failed", { name });
/** The same below the name of the mailbox. */
export const troubleShort = ({ state }: Account): string =>
  t(state.kind === "sign_in_needed" ? "mailboxes.trouble_sign_in_short" : "mailboxes.trouble_failed_short");
/** Opens the place where the trouble can be solved. */
export const helpMailbox = (account: Account): void =>
  account.state.kind === "sign_in_needed" ? signIn(account) : editMailbox(account.id);

export function confirmRemove(account: Account): void {
  notices.ask({
    title: t("mailboxes.remove_title", { name: account.name }),
    text: t("mailboxes.remove_text"),
    yes: t("common.remove"),
    act: () => {
      void removeAccount(account.id)
        .then(() => {
          edit.leave(account);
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
    { text: t("mailboxes.edit"), icon: "pen", act: () => editMailbox(account.id) },
    ...(account.state.kind === "sign_in_needed"
      ? [{ text: t("mailboxes.sign_in_again"), icon: "refresh" as const, act: () => signIn(account) }]
      : []),
  ],
  [{ text: t("mailboxes.remove"), icon: "bin", danger: true, act: () => confirmRemove(account) }],
];

export const mailboxes: Feature = {
  id: "mailboxes",
  start: () => connect.start(),
  Layers: ConnectSheet,
  pages: [{ id: "mailboxes", name: "mailboxes.title", icon: "all", order: 100, Body: MailboxPage }],
  settings: [
    {
      id: "mailboxes",
      name: "mailboxes.title",
      icon: "all",
      order: 30,
      value: () => t("mailboxes.connected", { n: connected.all.length }),
      finds: () => [t("mailboxes.add"), ...connected.all.flatMap(({ name, address }) => [name, address])],
      Body: MailboxSettings,
    },
  ],
};
