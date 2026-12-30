import { tick } from "svelte";
import { CallError, type MailRow, type StartDraft } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { layers } from "$lib/state/layers.svelte";
import { errorText, notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { addMailbox } from "$features/mailboxes";
import { whenInText } from "$features/schedule";
import { planMail, takeBack } from "$features/schedule/api";
import { closeDraft, getDraft, openDraft, startDraft } from "./api";
import { introOf } from "./intro";
import { Letter, type Field } from "./letter.svelte";

const shorten = (text: string) => (text.length > 60 ? `${text.slice(0, 60)}…` : text);

/** The window where a mail is written, and what happens when it closes. */
class Desk {
  open = $state(false);
  letter = $state.raw<Letter | null>(null);
  /** The field that should get the keyboard. It takes it by itself. */
  wanted = $state<Field | null>(null);
  /** The button that asked for the menu of senders. */
  picking = $state.raw<HTMLElement | null>(null);
  /** The names of the days depend on it. */
  now = $state(Date.now());
  #fetching = false;
  #turn: Promise<void> = Promise.resolve();
  /** Mails that are being put away or sent behind the closed window. */
  #running = 0;
  /** Mails that could not be put away while another one was open. */
  #lost: Letter[] = [];

  write(start: StartDraft): void {
    if (mailboxes.loaded && mailboxes.all.length === 0) {
      addMailbox();
      return;
    }
    const account = start.account ?? (start.answer ? undefined : (place.account ?? undefined));
    void this.#bring(async () => {
      const draft = await startDraft({ ...start, account });
      return new Letter(draft, null, false, draft.original && introOf(draft.original));
    });
  }

  resume(id: number, at: number | null): void {
    void this.#bring(async () => new Letter(await getDraft(id), at, true), true);
  }

  goOn(mail: MailRow): void {
    void this.#bring(async () => new Letter(await openDraft(mail.id)));
  }

  /** The window goes away at once, everything else happens behind it. */
  close(): void {
    this.#leave();
    this.#showLost();
  }

  send(): void {
    const { letter } = this;
    if (!this.open || !letter || letter.sending || this.timeIsOver() || !this.#ready(letter)) return;
    void this.#send(letter);
  }

  /** Whoever leaves the page now would lose something. */
  get unfinished(): boolean {
    return this.#running > 0 || this.#lost.length > 0 || (this.open && this.letter?.files.busy === true);
  }

  /** Looks at the clock. A chosen time that has passed meanwhile must not become "right away" without a word. */
  timeIsOver(): boolean {
    this.now = Date.now();
    const over = this.letter?.forgetTime() ?? false;
    if (over) notices.say(t("compose.time_over"));
    return over;
  }

  #leave(): void {
    const { letter } = this;
    if (!this.open || !letter) return;
    this.open = false;
    void this.#during(this.#putAway(letter)).catch((error: unknown) => {
      this.#bringBack(letter, error);
      if (letter.stuck && this.letter === letter) this.#offerWayOut(letter);
      letter.stuck = true;
    });
  }

  async #during(work: Promise<void>): Promise<void> {
    this.#running += 1;
    try {
      await work;
    } finally {
      this.#running -= 1;
    }
  }

  /**
   * Opens what `get` brings. Meanwhile, a second press on a button for a new mail is a mistake. But an "Undo", or a
   * planned mail that was stopped already, must come in any case: these are `sure` and wait for their turn.
   */
  #bring(get: () => Promise<Letter>, sure = false): Promise<void> {
    if (this.#fetching && !sure) return this.#turn;
    this.#fetching = true;
    const turn = this.#turn.then(() => this.#fetch(get));
    this.#turn = turn;
    void turn.then(() => {
      if (this.#turn === turn) this.#fetching = false;
    });
    return turn;
  }

  async #fetch(get: () => Promise<Letter>): Promise<void> {
    // Whoever types ahead already means the window, not the mail behind it.
    const done = this.open ? () => {} : layers.push(() => {});
    try {
      const letter = await get();
      if (this.open && this.letter?.id === letter.id) return;
      if (this.open) {
        this.#leave();
        await tick();
      }
      this.#show(letter);
    } catch (error) {
      notices.fail(error);
    } finally {
      done();
    }
  }

  #show(letter: Letter): void {
    this.#lost = this.#lost.filter((other) => other !== letter);
    this.letter = letter;
    this.open = true;
  }

  #showLost(): void {
    const [letter] = this.#lost;
    if (letter && !this.open) this.#show(letter);
  }

  /** Something went wrong behind the closed window. The mail comes back, so that nothing is lost. */
  #bringBack(letter: Letter, error: unknown): void {
    if (this.open) {
      this.#lost.push(letter);
      const subject = letter.subject || t("list.no_subject");
      const text = t("compose.not_saved", { subject, reason: errorText(CallError.from(error)) });
      notices.say(text, () => void this.#bring(() => Promise.resolve(letter), true));
      return;
    }
    notices.fail(error);
    this.#show(letter);
  }

  /** A mail that can never be saved must not keep the window open forever. */
  #offerWayOut(letter: Letter): void {
    notices.ask({
      title: t("compose.give_up_title"),
      text: t("compose.give_up_text"),
      yes: t("common.close"),
      act: () => {
        if (this.letter === letter) this.open = false;
        this.#showLost();
      },
    });
  }

  async #putAway(letter: Letter): Promise<void> {
    letter.settle();
    await letter.files.removeFailed();
    await letter.files.settled();
    const [failed] = letter.files.failed;
    if (failed) throw failed.error;
    await letter.saver.now();
    if (letter.planned) {
      const at = letter.leavesAt;
      if (at !== null) {
        await planMail(letter.id, at);
        notices.say(t("compose.leaves", { when: whenInText(at) }));
        return;
      }
      await takeBack(letter.id);
      letter.planned = false;
    }
    const { kept } = await closeDraft(letter.id);
    if (!kept) return;
    notices.say(
      t(letter.leavesAt === null ? "compose.saved" : "compose.saved_only"),
      () => void this.#bring(async () => new Letter(await getDraft(letter.id), letter.at), true),
    );
  }

  #ready(letter: Letter): boolean {
    letter.settle();
    const { problem } = letter;
    if (problem) {
      this.wanted = problem.field;
      const { wrong } = problem;
      notices.say(wrong ? t("compose.wrong_address", { address: shorten(wrong.address || wrong.name) }) : t("error.recipient_missing"));
      return false;
    }
    if (letter.files.failed.length > 0) {
      notices.say(t("compose.file_missing"));
      return false;
    }
    return true;
  }

  async #send(letter: Letter): Promise<void> {
    letter.sending = true;
    await letter.files.settled();
    letter.sending = false;
    // Meanwhile the window may have been closed, or the mail changed.
    if (!this.open || this.letter !== letter || this.timeIsOver() || !this.#ready(letter)) return;
    this.open = false;
    this.#showLost();
    await this.#during(this.#plan(letter)).catch((error: unknown) => this.#bringBack(letter, error));
  }

  async #plan(letter: Letter): Promise<void> {
    await letter.saver.now(true);
    const at = letter.leavesAt;
    await planMail(letter.id, at);
    const mailbox = mailboxes.get(letter.account)?.name ?? "";
    notices.say(at === null ? t("compose.sent", { mailbox }) : t("compose.leaves", { when: whenInText(at) }), () => {
      // Right now, also when another mail is still on its way to the window. Its time runs out.
      const back = takeBack(letter.id);
      back.catch(() => {});
      void this.#bring(async () => {
        await back;
        letter.planned = false;
        return letter;
      }, true);
    });
  }
}

export const desk = new Desk();
