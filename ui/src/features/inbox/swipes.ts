import type { MailRow } from "$lib/api";
import { t } from "$lib/i18n";
import type { SwipeChoice } from "$lib/state/prefs.svelte";
import type { IconName } from "$lib/ui/icons";
import type { SwipeAction } from "$lib/ui/Swipe.svelte";
import { box } from "./box.svelte";
import { archiveOrReturn, movable } from "./menu";

/** The choices of the settings. */
export const swipeChoice = (choice: SwipeChoice): { text: string; icon: IconName } =>
  ({
    archive: { text: t("mail.archive"), icon: "archive" as const },
    delete: { text: t("common.delete"), icon: "bin" as const },
    read: { text: t("swipe.read"), icon: "mailopen" as const },
    star: { text: t("mail.star"), icon: "star" as const },
    none: { text: t("swipe.none"), icon: "stop" as const },
  })[choice];

/** What the choice means for this mail. Nothing, when it makes no sense there. */
export function swipeAction(mail: MailRow, choice: SwipeChoice): SwipeAction | undefined {
  switch (choice) {
    case "archive": {
      if (!movable(mail)) return;
      const inbox = mail.folder === "inbox";
      return {
        text: inbox ? t("mail.archive") : t("mail.move_to_inbox"),
        icon: inbox ? "archive" : "inbox",
        tone: "accent",
        leaves: box.leaves(inbox ? "archive" : "inbox"),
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
        leaves: mail.starred && box.view === "starred",
        act: () => box.mark([mail], { starred: !mail.starred }),
      };
    case "none":
  }
}
