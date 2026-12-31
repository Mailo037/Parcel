import type { Mail, MailRow } from "$lib/api";
import { copy } from "$lib/copy";
import { t } from "$lib/i18n";
import type { MenuGroups, MenuItem } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";
import { screen } from "$lib/state/screen.svelte";
import { features } from "$features";
import { actionsFor } from "./actions";
import { box } from "./box.svelte";
import { looks } from "./looks.svelte";
import { hasOwnColours, paperFor } from "./mailDoc";
import { inInbox } from "./rows";

const safely = (work: Promise<unknown>) => void work.catch((error: unknown) => notices.fail(error));

/** Mail that the person wrote stays where it is. Only received mail can be archived or be spam. */
export const received = (mail: MailRow) => mail.folder !== "drafts" && mail.folder !== "sent";

/** Own mail from the bin would end up in the inbox. That is only in the menu, where nobody does it by accident. */
export const movable = (mail: MailRow) => received(mail) && (!mail.outgoing || mail.folder === "inbox");

/** Out of the inbox goes to the archive, everything else that was received goes back to the inbox. */
export function archiveOrReturn(mail: MailRow): Promise<void> {
  if (!received(mail)) return Promise.resolve();
  const work = inInbox(mail) ? box.move(mail, "archive", t("mail.archived")) : box.move(mail, "inbox", t("mail.moved_to_inbox"));
  return work.catch((error: unknown) => notices.fail(error));
}

/** In the dark theme a designed mail stays on light paper, and every mail can be turned around. */
function turnAround(mail: MailRow | Mail): MenuItem[] {
  if (screen.theme !== "dark" || !("body" in mail) || !mail.body.html) return [];
  const turned = looks.turned.has(mail.id);
  const light = paperFor(hasOwnColours(mail.body.html), true, turned).paper === "card";
  return [
    {
      text: light ? t("mail.look_dark") : t("mail.look_light"),
      icon: light ? "moon" : "sun",
      act: () => void (turned ? looks.turned.delete(mail.id) : looks.turned.add(mail.id)),
    },
  ];
}

/** The other side of a mail: who wrote it, or everybody who gets it. */
function copyAddress(mail: MailRow): MenuItem[] {
  const people = (mail.outgoing ? mail.to : [mail.from]).filter((person) => person.address);
  if (people.length === 0) return [];
  return [
    {
      text: people.length === 1 ? t("mail.copy_address") : t("mail.copy_addresses"),
      icon: "copy",
      act: () => copy(people.map((person) => person.address).join(", ")),
    },
  ];
}

/** Starts choosing several mails. The desktop has its keys and its room for buttons instead. */
const select = (mail: MailRow): MenuItem[] =>
  screen.phone && !box.reading ? [{ text: t("mail.select"), icon: "check", act: () => box.pick(mail) }] : [];

/** Right click, long press and the three dots show these. */
export function mailMenu(mail: MailRow | Mail): MenuGroups {
  return [
    features.flatMap((feature) => feature.mailMenu?.(mail) ?? []),
    [
      {
        text: mail.unread ? t("mail.mark_read") : t("mail.mark_unread"),
        icon: mail.unread ? "mailopen" : "mail",
        act: () => safely(box.mark([mail], { unread: !mail.unread })),
      },
      {
        text: mail.starred ? t("mail.unstar") : t("mail.star"),
        icon: "star",
        act: () => safely(box.mark([mail], { starred: !mail.starred })),
      },
      ...actionsFor([mail]).map(({ action, mails }) => ({
        text: action.name(mails),
        icon: action.icon,
        act: () => action.act(mails, null),
      })),
      ...(received(mail)
        ? [
            {
              text: inInbox(mail) ? t("mail.archive") : t("mail.move_to_inbox"),
              icon: inInbox(mail) ? ("archive" as const) : ("inbox" as const),
              act: () => void archiveOrReturn(mail),
            },
            ...(mail.folder === "inbox" || mail.folder === "archive"
              ? [{ text: t("mail.mark_spam"), icon: "spam" as const, act: () => safely(box.move(mail, "spam", t("mail.moved_to_spam"))) }]
              : []),
          ]
        : []),
      ...turnAround(mail),
    ],
    [...copyAddress(mail), ...select(mail)],
    [{ text: t("common.delete"), icon: "bin", danger: true, act: () => box.remove(mail) }],
  ];
}
