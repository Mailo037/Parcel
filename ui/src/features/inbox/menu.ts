import type { Mail, MailRow } from "$lib/api";
import { t } from "$lib/i18n";
import type { MenuGroups, MenuItem } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";
import { screen } from "$lib/state/screen.svelte";
import { features } from "$features";
import { box } from "./box.svelte";
import { looks } from "./looks.svelte";
import { hasOwnColours, paperFor } from "./mailDoc";

const safely = (work: Promise<unknown>) => void work.catch((error: unknown) => notices.fail(error));

/** Mail that the person wrote stays where it is. Only received mail can be archived or be spam. */
const received = (mail: MailRow) => mail.folder !== "drafts" && mail.folder !== "sent";

/** Out of the inbox goes to the archive, everything else that was received goes back to the inbox. */
export function archiveOrReturn(mail: MailRow): void {
  if (!received(mail)) return;
  if (mail.folder === "inbox") safely(box.move(mail, "archive", t("mail.archived")));
  else safely(box.move(mail, "inbox", t("mail.moved_to_inbox")));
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
      ...(received(mail)
        ? [
            {
              text: mail.folder === "inbox" ? t("mail.archive") : t("mail.move_to_inbox"),
              icon: mail.folder === "inbox" ? ("archive" as const) : ("inbox" as const),
              act: () => archiveOrReturn(mail),
            },
            ...(mail.folder === "inbox" || mail.folder === "archive"
              ? [{ text: t("mail.mark_spam"), icon: "spam" as const, act: () => safely(box.move(mail, "spam", t("mail.moved_to_spam"))) }]
              : []),
          ]
        : []),
      ...turnAround(mail),
    ],
    [{ text: t("common.delete"), icon: "bin", danger: true, act: () => box.remove(mail) }],
  ];
}
