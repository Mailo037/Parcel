import { CallError, type Account, type Stamp } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { tryAgain, updateAccount } from "./api";
import { failText } from "./connect.svelte";

/** The sheet that changes a connected mailbox. */
class EditMailbox {
  open = $state(false);
  account = $state.raw<Account | null>(null);
  name = $state("");
  senderName = $state("");
  stamp = $state<Stamp>("other");
  busy = $state(false);
  wrong = $state("");

  /** How the mailbox is doing changes while the sheet is open. */
  readonly state = $derived((this.account && mailboxes.get(this.account.id)?.state) ?? { kind: "ready" as const });

  show(id: string): void {
    const account = mailboxes.get(id);
    if (!account) return;
    this.account = account;
    this.name = account.name;
    this.senderName = account.sender_name;
    this.stamp = account.stamp;
    this.busy = false;
    this.wrong = "";
    this.open = true;
  }

  close(): void {
    this.open = false;
  }

  async save(): Promise<void> {
    const { account } = this;
    if (!account || this.busy) return;
    this.busy = true;
    this.wrong = "";
    try {
      const name = this.name.trim() || account.name;
      await updateAccount({ id: account.id, name, sender_name: this.senderName.trim(), stamp: this.stamp });
      this.open = false;
    } catch (error) {
      this.wrong = failText(CallError.from(error));
    } finally {
      this.busy = false;
    }
  }

  async tryAgain(): Promise<void> {
    if (!this.account) return;
    try {
      await tryAgain(this.account.id);
      notices.say(t("mailboxes.trying", { name: this.account.name }));
      this.open = false;
    } catch (error) {
      this.wrong = failText(CallError.from(error));
    }
  }
}

export const edit = new EditMailbox();
