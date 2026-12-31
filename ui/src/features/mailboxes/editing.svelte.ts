import { CallError, type Account, type Color, type Stamp } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { settings } from "$lib/state/settings.svelte";
import { tryAgain, updateAccount } from "./api";
import { failText } from "./connect.svelte";

/** What somebody types on the page that changes a connected mailbox. */
class EditMailbox {
  account = $state.raw<Account | null>(null);
  name = $state("");
  senderName = $state("");
  stamp = $state<Stamp>("other");
  color = $state<Color>("blue");
  busy = $state(false);
  wrong = $state("");

  /** How the mailbox is doing changes while the page is open. */
  readonly state = $derived((this.account && mailboxes.get(this.account.id)?.state) ?? { kind: "ready" as const });

  /** Takes a mailbox. Returns false when it is gone. */
  load(id: string): boolean {
    const account = mailboxes.get(id);
    if (!account) return false;
    this.account = account;
    this.name = account.name;
    this.senderName = account.sender_name;
    this.stamp = account.stamp;
    this.color = account.color;
    this.busy = false;
    this.wrong = "";
    return true;
  }

  async save(): Promise<void> {
    const { account } = this;
    if (!account || this.busy) return;
    this.busy = true;
    this.wrong = "";
    try {
      const name = this.name.trim() || account.name;
      await updateAccount({ id: account.id, name, sender_name: this.senderName.trim(), stamp: this.stamp, color: this.color });
      this.leave(account);
    } catch (error) {
      this.wrong = failText(CallError.from(error));
    } finally {
      this.busy = false;
    }
  }

  async tryAgain(): Promise<void> {
    const { account } = this;
    if (!account) return;
    try {
      await tryAgain(account.id);
      notices.say(t("mailboxes.trying", { name: account.name }));
      this.leave(account);
    } catch (error) {
      this.wrong = failText(CallError.from(error));
    }
  }

  /** Goes back, unless somebody went somewhere else in the meantime. */
  leave(account: Account): void {
    if (settings.open && settings.inner?.name === "mailboxes.edit" && this.account?.id === account.id) settings.back();
  }
}

export const edit = new EditMailbox();
