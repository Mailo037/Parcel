import { tick } from "svelte";
import { host, type Allowed } from "$lib/api";
import { t } from "$lib/i18n";
import { layers } from "$lib/state/layers.svelte";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { getMail } from "$features/inbox/api";
import { box } from "$features/inbox/box.svelte";

/** Android has asked its question on this phone. From then on it is only in the settings. */
const ASKED = "parcel.asked_notifications";

/** What Android allows Parcel to do, and the mail behind a tapped notification. */
class Access {
  /** Null outside of the Android app. */
  now = $state.raw<Allowed | null>(null);

  start(): void {
    const phone = host().phone;
    if (!phone) return;
    phone.onTapped((mail) => void this.#open(mail).catch((error: unknown) => notices.fail(error)));
    // The person may have been on a page of Android and changed something there.
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) void this.look();
    });
    void this.look();
    $effect.root(() => {
      $effect(() =>
        phone.words({
          newMail: t("phone.new_mail"),
          lockedTitle: t("phone.locked_title"),
          lockedText: t("phone.locked_text"),
          tryAgain: t("common.try_again"),
          startOver: t("phone.start_over"),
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

  async #open(id: number): Promise<void> {
    const mail = await getMail(id);
    for (let open = layers.count; open > 0; open -= 1) {
      layers.closeTop();
      await tick();
    }
    place.only(null);
    place.go("inbox");
    // The list loads at the same time and must not choose another one.
    box.mail = mail;
    await box.show(mail);
  }
}

export const access = new Access();
