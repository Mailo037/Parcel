import { host, type MailRow } from "$lib/api";
import { toClipboard } from "$lib/copy";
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
  #told: ReturnType<typeof setTimeout> | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;

  start(): void {
    host().listen((event) => {
      if (event.kind === "mail_arrived") void this.#look(event.ids);
      if (event.kind === "mail_changed" && this.open && event.account === this.arrived?.account) void this.#follow();
    });
  }

  async copy(mail: MailRow): Promise<void> {
    if (!mail.code) return;
    try {
      await toClipboard(mail.code, true);
    } catch (error) {
      notices.fail(error);
      return;
    }
    this.copied = mail.id;
    clearTimeout(this.#told);
    this.#told = setTimeout(() => {
      this.copied = null;
      if (this.arrived?.id === mail.id) this.close();
    }, TOLD);
  }

  close(): void {
    clearTimeout(this.#timer);
    this.open = false;
  }

  async #look(ids: number[]): Promise<void> {
    // Without an answer there is no card. The code is still in the list.
    const mails = await Promise.all(
      [...ids]
        .sort((a, b) => b - a)
        .slice(0, LOOK)
        .map((id) => getMail(id).catch(() => null)),
    );
    const [mail] = mails
      .filter((one) => one !== null)
      .filter((one) => one.code && one.unread && Date.now() - one.date < NEW)
      .sort((a, b) => b.date - a.date);
    if (!mail) return;
    this.arrived = mail;
    this.open = true;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.close(), CARD);
  }

  /** Whoever has read the mail, here or on another device, does not need the card any more. */
  async #follow(): Promise<void> {
    const mail = this.arrived;
    if (!mail) return;
    const now = await getMail(mail.id).catch(() => null);
    if (this.arrived === mail && this.copied !== mail.id && !now?.unread) this.close();
  }
}

export const codes = new Codes();

export const fresh = (mail: MailRow, now = Date.now()): boolean => now - mail.date < FRESH;

/** Six digits are easier to read in two halves. Everything else stays as it was written. */
export const halves = (code: string): string[] =>
  /^\d{6}$|^\d{8}$/.test(code) ? [code.slice(0, code.length / 2), code.slice(code.length / 2)] : [code];

/** Read out one by one. Otherwise a screen reader makes a number of it. */
export const spelled = (code: string): string => Array.from(code).join(" ");
