import { host, type Allowed } from "$lib/api";
import { t } from "$lib/i18n";
import { layers } from "$lib/state/layers.svelte";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { openMail } from "$features/inbox/open";
import { write } from "$features/compose";

/** Android has asked its question on this phone. From then on it is only in the settings. */
const ASKED = "parcel.asked_notifications";

/** What Android allows Parcel to do, and the mail behind a tapped notification. */
class Access {
  /** Null outside of the Android app. */
  now = $state.raw<Allowed | null>(null);

  start(): void {
    const phone = host().phone;
    if (!phone) return;
    phone.onTapped((mail) => void openMail(mail).catch((error: unknown) => notices.fail(error)));
    phone.onWrite(() => write());
    // The person may have been on a page of Android and changed something there.
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) void this.look();
    });
    void this.look();
    $effect.root(() => {
      $effect(() =>
        phone.words({
          newMail: t("phone.new_mail"),
          // Android puts the code there itself, because the interface may not be there when it comes.
          copyCode: t("code.copy_this", { code: "{code}" }),
          copied: t("common.copied"),
          lockedTitle: t("phone.locked_title"),
          lockedText: t("phone.locked_text"),
          tryAgain: t("common.try_again"),
          startOver: t("phone.start_over"),
          // For the widget on the home screen.
          inbox: t("folder.inbox"),
          write: t("compose.write"),
          allRead: t("empty.unread"),
        }),
      );
      // The question comes when it makes sense: there is a mailbox, and nothing else is going on.
      $effect(() => {
        if (mailboxes.all.length > 0 && layers.count === 0 && this.now?.notifications === "ask" && !localStorage.getItem(ASKED))
          void this.notifications();
      });
      // Its server may be in the home network, and Android may want to ask about that by now.
      const lost = $derived(mailboxes.all.some((account) => account.provider === "other" && account.state.kind === "offline"));
      let asked = false;
      $effect(() => {
        if (asked || !lost || layers.count > 0 || document.hidden) return;
        asked = true;
        void phone.allowServers([]);
      });
    });
  }

  async look(): Promise<void> {
    this.now =
      (await host()
        .phone?.allowed()
        .catch(() => null)) ?? null;
  }

  /** Android shows its question, or its settings once it does not show the question any more. */
  async notifications(): Promise<void> {
    localStorage.setItem(ASKED, "yes");
    if (this.now?.notifications !== "ask") host().phone?.openSettings("notifications");
    else this.now = (await host().phone?.askNotifications()) ?? null;
  }

  onTime(): void {
    host().phone?.openSettings("on_time");
  }
}

export const access = new Access();
