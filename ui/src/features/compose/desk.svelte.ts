import { tick } from "svelte";
import { CallError, type MailRow, type StartDraft } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { errorText, notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { addMailbox } from "$features/mailboxes";
import { whenInText } from "$features/schedule";
import { planMail, takeBack } from "$features/schedule/api";
import { closeDraft, getDraft, openDraft, startDraft } from "./api";
import { introOf } from "./intro";
import { Letter, type Field } from "./letter.svelte";

/** The window where a mail is written, and what happens when it closes. */
class Desk {
  open = $state(false);
  letter = $state.raw<Letter | null>(null);
  /** The field that should get the keyboard. It takes it by itself. */
  wanted = $state<Field | null>(null);
  /** The button that asked for the menu of senders. */
  picking = $state.raw<HTMLElement | null>(null);
  #fetching = false;

  write(start: StartDraft): void {
    if (mailboxes.loaded && mailboxes.all.length === 0) {
      addMailbox();
      return;
    }
    const account = start.account ?? (start.answer ? undefined : (place.account ?? undefined));
    void this.#bring(async () => {
      const draft = await startDraft({ ...start, account });
      if (draft.original) draft.original_intro = introOf(draft.original);
      return new Letter(draft);
    });
  }

  resume(id: number, at: number | null): void {
    void this.#bring(async () => new Letter(await getDraft(id), at, true));
  }

  goOn(mail: MailRow): void {
    void this.#bring(async () => new Letter(await openDraft(mail.id)));
  }

  /** The window goes away at once, everything else happens behind it. */
  close(): void {
    const { letter } = this;
    if (!this.open || !letter) return;
    this.open = false;
    void this.#putAway(letter).catch((error: unknown) => {
      this.#bringBack(letter, error);
      if (letter.stuck) this.#offerWayOut();
      letter.stuck = true;
    });
  }

  send(): void {
    const { letter } = this;
    if (!this.open || !letter || letter.sending || !this.#ready(letter)) return;
    void this.#send(letter);
  }

  async #bring(get: () => Promise<Letter>): Promise<void> {
    if (this.#fetching) return;
    this.#fetching = true;
    try {
      const letter = await get();
      if (this.open) {
        this.close();
        await tick();
      }
      this.#show(letter);
    } catch (error) {
      notices.fail(error);
    } finally {
      this.#fetching = false;
    }
  }

  #show(letter: Letter): void {
    this.letter = letter;
    this.open = true;
  }

  /** Something went wrong behind the closed window. The mail comes back, so that nothing is lost. */
  #bringBack(letter: Letter, error: unknown): void {
    if (this.open) {
      notices.say(errorText(CallError.from(error)), () => void this.#bring(() => Promise.resolve(letter)));
      return;
    }
    notices.fail(error);
    this.#show(letter);
  }

  /** A mail that can never be saved must not keep the window open forever. */
  #offerWayOut(): void {
    notices.ask({
      title: t("compose.give_up_title"),
      text: t("compose.give_up_text"),
      yes: t("common.close"),
      act: () => (this.open = false),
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
    if (kept) notices.say(t("compose.saved"), () => void this.#bring(async () => new Letter(await getDraft(letter.id), letter.at)));
  }

  #ready(letter: Letter): boolean {
    letter.settle();
    const { problem } = letter;
    if (problem) {
      this.wanted = problem.field;
      notices.say(t(`error.${problem.code}`));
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
    if (!this.open || this.letter !== letter || !this.#ready(letter)) return;
    this.open = false;
    try {
      await letter.saver.now(true);
      const at = letter.leavesAt;
      await planMail(letter.id, at);
      const mailbox = mailboxes.get(letter.account)?.name ?? "";
      notices.say(at === null ? t("compose.sent", { mailbox }) : t("compose.leaves", { when: whenInText(at) }), () => {
        void this.#bring(async () => {
          await takeBack(letter.id);
          letter.planned = false;
          return letter;
        });
      });
    } catch (error) {
      this.#bringBack(letter, error);
    }
  }
}

export const desk = new Desk();
