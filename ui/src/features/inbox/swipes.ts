import type { MailRow } from "$lib/api";
import { t } from "$lib/i18n";
import type { SwipeChoice } from "$lib/state/prefs.svelte";
import type { IconName } from "$lib/ui/icons";
import type { SwipeAction } from "$lib/ui/Swipe.svelte";
import { mailActions } from "./actions";
import { box } from "./box.svelte";
import { archiveOrReturn, movable } from "./menu";
import { inInbox } from "./rows";

interface Choice {
  id: SwipeChoice;
  text: string;
  icon: IconName;
}

/** The choices of the settings. The last one is nothing at all. */
export const swipeChoices = (): Choice[] => [
  { id: "archive", text: t("mail.archive"), icon: "archive" },
  { id: "delete", text: t("common.delete"), icon: "bin" },
  { id: "read", text: t("swipe.read"), icon: "mailopen" },
  { id: "star", text: t("mail.star"), icon: "star" },
  ...mailActions().map(({ id, name, icon }) => ({ id, text: name([]), icon })),
  { id: "none", text: t("swipe.none"), icon: "stop" },
];

/** What was chosen. When it came from a feature that is gone by now, that is nothing. */
export function swipeChoice(choice: SwipeChoice): Choice {
  const all = swipeChoices();
  return all.find(({ id }) => id === choice) ?? all.at(-1)!;
}

/** What the choice means for this mail. Nothing, when it makes no sense there. */
export function swipeAction(mail: MailRow, choice: SwipeChoice): SwipeAction | undefined {
  switch (choice) {
    case "archive": {
      if (!movable(mail)) return;
      const inbox = inInbox(mail);
      return {
        text: inbox ? t("mail.archive") : t("mail.move_to_inbox"),
        icon: inbox ? "archive" : "inbox",
        tone: "accent",
        leaves: box.leaves({ folder: inbox ? "archive" : "inbox" }),
        act: () => archiveOrReturn(mail),
      };
    }
    case "delete":
      return {
        text: t("common.delete"),
        icon: "bin",
        tone: "danger",
        leaves: !box.forGood([mail]),
        act: () => box.discard(mail),
      };
    case "read":
      return {
        text: mail.unread ? t("mail.mark_read") : t("mail.mark_unread"),
        icon: mail.unread ? "mailopen" : "mail",
        tone: "calm",
        act: () => box.mark([mail], { unread: !mail.unread }),
      };
    case "star":
      return {
        text: mail.starred ? t("mail.unstar") : t("mail.star"),
        icon: "star",
        tone: "calm",
        leaves: mail.starred && !box.lens && box.view === "starred",
        act: () => box.mark([mail], { starred: !mail.starred }),
      };
    default: {
      const action = mailActions().find(({ id }) => id === choice);
      if (!action?.fits(mail)) return;
      // Such an action may ask something first, so the row comes back before anything happens to it.
      return { text: action.name([mail]), icon: action.icon, tone: "accent", act: () => action.act([mail], null) };
    }
  }
}
