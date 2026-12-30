import { CallError, host, type MailRow } from "$lib/api";
import { toClipboard } from "$lib/copy";
import { t } from "$lib/i18n";
import { notices } from "$lib/state/notices.svelte";
import { getMail } from "$features/inbox/api";

const MINUTE = 60_000;
/** Nobody needs a code from yesterday in the list. In its mail it stays. */
const FRESH = 24 * 60 * MINUTE;
/** Mail can be late, or wait until the computer wakes up. The code of an old one is not worth a card. */
const NEW = 15 * MINUTE;
/** The card goes by itself after this time. Few codes work for longer. */
const CARD = 5 * MINUTE;
const TOLD = 2_000;
/** A mailbox can bring many mails at once. The newest ones are enough. */
const LOOK = 5;

class Codes {
  /** The mail whose code was just copied. Its button says so for a moment. */
  copied = $state<number | null>(null);
  /** A mail that just came and has a code. It stays while the card goes away, so that the card does not go empty. */
  arrived = $state.raw<MailRow | null>(null);
  open = $state(false);
  /** The last code that was copied needs no card any more, not even one that is still on its way. */
  #done = 0;
  #until = 0;
  #told: ReturnType<typeof setTimeout> | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;

  start(): void {
    host().listen((event) => {
      if (event.kind === "mail_arrived") this.#look(event.ids);
      if (event.kind === "mail_changed" && this.open && event.account === this.arrived?.account) void this.#follow();
    });
    // From the notification, while nobody saw this page.
    host().phone?.onCopied((mail) => {
      this.#done = mail;
      if (this.arrived?.id === mail) this.close();
    });
    // The timer of the card stands still while the phone sleeps.
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden && this.open && Date.now() >= this.#until) this.close();
    });
  }

  /** `say` is for a place without a button that could show the tick. */
  async copy(mail: MailRow, say = false): Promise<void> {
    if (!mail.code) return;
    try {
      const told = await toClipboard(mail.code, true);
      if (say && !told) notices.say(t("common.copied"));
    } catch (error) {
      notices.fail(error);
      return;
    }
    this.#done = mail.id;
    this.copied = mail.id;
    clearTimeout(this.#told);
    this.#told = setTimeout(() => (this.copied = null), TOLD);
    const card = this.arrived;
    if (card?.id === mail.id) setTimeout(() => this.arrived === card && this.close(), TOLD);
  }

  close(): void {
    clearTimeout(this.#timer);
    this.open = false;
  }

  /** Each one by itself, because a long mail next to it can take a while. */
  #look(ids: number[]): void {
    const newest = [...ids].sort((a, b) => b - a).slice(0, LOOK);
    // Without an answer there is no card. The code is still in the list.
    for (const id of newest)
      void getMail(id).then(
        (mail) => this.#offer(mail),
        () => {},
      );
  }

  #offer(mail: MailRow): void {
    if (!mail.code || !mail.unread || mail.id === this.#done || Date.now() - mail.date >= NEW) return;
    // Mailboxes answer one after the other. The newest code is the one that the person waits for.
    if (this.open && this.arrived && this.arrived.date > mail.date) return;
    this.arrived = mail;
    this.open = true;
    this.#until = Date.now() + CARD;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.close(), CARD);
  }

  /** Whoever has read or deleted the mail, here or on another device, does not need the card any more. */
  async #follow(): Promise<void> {
    const mail = this.arrived;
    if (!mail) return;
    let gone: boolean;
    try {
      const now = await getMail(mail.id);
      gone = !now.unread || now.folder === "bin" || now.folder === "spam";
    } catch (error) {
      gone = CallError.from(error).code === "not_found";
    }
    if (gone && this.arrived === mail && this.copied !== mail.id) this.close();
  }
}

export const codes = new Codes();

export const fresh = (mail: MailRow, now = Date.now()): boolean => now - mail.date < FRESH;

/** Six digits are easier to read in two halves. Everything else stays as it was written. */
export const halves = (code: string): string[] =>
  /^\d{6}$|^\d{8}$/.test(code) ? [code.slice(0, code.length / 2), code.slice(code.length / 2)] : [code];

/** Read out one by one. Otherwise a screen reader makes a number of it. */
export const spelled = (code: string): string => Array.from(code).join(" ");
