import "./compose.css";
import type { MailRow, StartDraft } from "$lib/api";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import type { MenuItem } from "$lib/state/menu.svelte";
import { box } from "$features/inbox/box.svelte";
import { desk } from "./desk.svelte";
import Footer from "./Footer.svelte";
import Layers from "./Layers.svelte";
import { reachesMore } from "./people";

/** Opens the window for a new mail. */
export const write = (start: StartDraft = {}): void => desk.write(start);

/** Goes on writing a mail that is known already. `at` is the time it was planned for, or null. */
export const resume = (id: number, at: number | null): void => desk.resume(id, at);

/** Opens a mail from the drafts folder. */
export const goOn = (mail: MailRow): void => desk.goOn(mail);

const isDraft = (mail: MailRow) => mail.folder === "drafts";

function mailMenu(mail: MailRow): MenuItem[] {
  if (isDraft(mail)) return [{ text: t("compose.go_on"), icon: "pen", act: () => goOn(mail) }];
  // A row of a list does not know who got a copy, the open mail does.
  const known = box.mail?.id === mail.id ? box.mail : mail;
  const own = mailboxes.all.map((account) => account.address);
  return [
    { text: t("compose.reply"), icon: "reply", act: () => write({ answer: { mail: mail.id, how: "reply" } }) },
    ...(reachesMore(known, own)
      ? [{ text: t("compose.reply_all"), icon: "reply" as const, act: () => write({ answer: { mail: mail.id, how: "reply_all" } }) }]
      : []),
    { text: t("compose.forward"), icon: "forward", act: () => write({ answer: { mail: mail.id, how: "forward" } }) },
  ];
}

function answer(how: "reply" | "reply_all" | "forward"): void {
  const mail = box.aimed;
  if (mail && !isDraft(mail)) write({ answer: { mail: mail.id, how } });
}

export const compose: Feature = {
  id: "compose",
  main: { name: "compose.write", icon: "pen", act: () => write() },
  mailMenu,
  accountMenu: (account) => [{ text: t("compose.write_from"), icon: "pen", act: () => write({ account: account.id }) }],
  personMenu: (person) => [{ text: t("compose.write_to"), icon: "pen", act: () => write({ to: [person] }) }],
  fileMenu: (mail, { part }) => [
    { text: t("compose.send_file"), icon: "send", act: () => write({ account: mail.account, files: [{ mail: mail.id, part }] }) },
  ],
  openMail: (mail) => {
    if (isDraft(mail)) goOn(mail);
    return isDraft(mail);
  },
  MailFooter: Footer,
  Layers,
  keys: {
    c: () => write(),
    r: () => answer("reply"),
    a: () => answer("reply_all"),
    f: () => answer("forward"),
  },
};
