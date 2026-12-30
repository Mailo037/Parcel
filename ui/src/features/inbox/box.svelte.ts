import { host, type FolderRole, type Mail, type MailRow, type View } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";
import { features, folder } from "$features";
import { eraseMail, getMail, listMail, markMail, moveMail, refreshMail } from "./api";

/** Time a row needs to fold away. The same as in inbox.css. */
const LEAVE = 220;
const PAGE = 60;

/** The list on screen, the mail that is open, and everything that can happen to a mail. */
class Box {
  rows = $state.raw<MailRow[]>([]);
  next = $state<string | undefined>();
  unreadOnly = $state(false);
  /** The list in `rows` belongs to the place where the person is now. */
  ready = $state(false);
  failed = $state(false);
  selected = $state<number | null>(null);
  mail = $state.raw<Mail | null>(null);
  /** On the phone the open mail covers the list. */
  reading = $state(false);
  leaving = $state.raw<ReadonlySet<number>>(new Set());
  #turn = 0;
  #openTurn = 0;
  #again: ReturnType<typeof setTimeout> | undefined;
  #loadingMore = false;

  get view(): View {
    return place.folder as View;
  }

  start(): void {
    host().listen((event) => {
      if (event.kind !== "mail_changed") return;
      if (place.account && event.account !== place.account) return;
      // A sync reports many changes in a row. One reload is enough for all of them.
      clearTimeout(this.#again);
      this.#again = setTimeout(() => void this.reload(), 150);
    });
  }

  /** Loads the list for the place where the person is. Older answers that come late are dropped. */
  async load(): Promise<void> {
    const turn = ++this.#turn;
    this.ready = false;
    try {
      const page = await listMail({ view: this.view, account: place.account ?? undefined, unread_only: this.unreadOnly, limit: PAGE });
      if (turn !== this.#turn) return;
      this.rows = page.mails;
      this.next = page.next;
      this.failed = false;
      if (!screen.phone) {
        const first = this.rows.find((row) => row.id === this.selected) ?? this.rows[0];
        if (!first) this.close();
        else if (first.id !== this.mail?.id) void this.show(first, false);
      }
    } catch (error) {
      if (turn !== this.#turn) return;
      this.failed = true;
      notices.fail(error);
    } finally {
      if (turn === this.#turn) this.ready = true;
    }
  }

  /** The same place again, with as many rows as before, so that the list does not jump. */
  async reload(): Promise<void> {
    // A folder of another feature brings its own list.
    if (folder(place.folder).List) return;
    const turn = ++this.#turn;
    try {
      const limit = Math.min(200, Math.max(PAGE, this.rows.length));
      const page = await listMail({ view: this.view, account: place.account ?? undefined, unread_only: this.unreadOnly, limit });
      if (turn !== this.#turn) return;
      this.rows = page.mails;
      this.next = page.next;
      this.ready = true;
      this.failed = false;
      const open = this.mail && this.rows.find((row) => row.id === this.mail?.id);
      if (open && this.mail) this.mail = { ...this.mail, ...open };
      // A draft that somebody went on writing comes back as a new mail, and a sent one does not come back.
      else if (this.view === "drafts" && this.mail?.folder === "drafts") {
        if (this.rows[0] && !screen.phone) void this.show(this.rows[0], false);
        else this.close();
      }
    } catch {
      // The old rows are still good. The next event tries again.
    }
  }

  async more(): Promise<void> {
    if (!this.next || this.#loadingMore) return;
    this.#loadingMore = true;
    const turn = this.#turn;
    try {
      const page = await listMail({
        view: this.view,
        account: place.account ?? undefined,
        unread_only: this.unreadOnly,
        cursor: this.next,
        limit: PAGE,
      });
      if (turn !== this.#turn) return;
      const known = new Set(this.rows.map((row) => row.id));
      this.rows = [...this.rows, ...page.mails.filter((row) => !known.has(row.id))];
      this.next = page.next;
    } catch (error) {
      notices.fail(error);
    } finally {
      this.#loadingMore = false;
    }
  }

  async refresh(): Promise<void> {
    try {
      await refreshMail(place.account ?? undefined);
    } catch (error) {
      notices.fail(error);
    }
  }

  /** The person clicked a mail. A feature may do something else with it than show it. */
  open(row: MailRow): void {
    if (!features.some((feature) => feature.openMail?.(row))) void this.show(row);
  }

  /** Opens a mail. `read` marks it as read, which only happens when a person opened it. */
  async show(row: MailRow, read = true): Promise<void> {
    const turn = ++this.#openTurn;
    this.selected = row.id;
    if (read && screen.phone) this.reading = true;
    try {
      const mail = await getMail(row.id);
      if (turn !== this.#openTurn) return;
      this.mail = mail;
      if (read && mail.unread) await this.mark([mail], { unread: false });
    } catch (error) {
      if (turn !== this.#openTurn) return;
      this.mail = null;
      this.reading = false;
      notices.fail(error);
    }
  }

  close(): void {
    this.#openTurn += 1;
    this.selected = null;
    this.mail = null;
    this.reading = false;
  }

  step(by: 1 | -1): void {
    const at = this.rows.findIndex((row) => row.id === this.selected);
    const row = this.rows[at + by];
    if (row) void this.show(row);
  }

  #patch(ids: number[], change: Partial<MailRow>): void {
    this.rows = this.rows.map((row) => (ids.includes(row.id) ? { ...row, ...change } : row));
    if (this.mail && ids.includes(this.mail.id)) this.mail = { ...this.mail, ...change };
  }

  /** Changes show at once. When the engine refuses, the old state comes back. */
  async mark(mails: MailRow[], change: { unread?: boolean; starred?: boolean }): Promise<void> {
    const ids = mails.map((mail) => mail.id);
    this.#patch(ids, change);
    try {
      await markMail(ids, change);
      void mailboxes.recount().catch(() => {});
    } catch (error) {
      for (const mail of mails) this.#patch([mail.id], { unread: mail.unread, starred: mail.starred });
      notices.fail(error);
    }
  }

  async move(mail: MailRow, to: FolderRole, text: string): Promise<void> {
    await this.#leave(mail, () => moveMail([mail.id], to));
    notices.say(text, () => {
      void moveMail([mail.id], mail.folder)
        .then(() => this.reload())
        .then(() => void this.show(mail, false))
        .catch((error: unknown) => notices.fail(error));
    });
  }

  remove(mail: MailRow): void {
    const subject = mail.subject || t("list.no_subject");
    const forGood = mail.folder === "bin" || mail.folder === "spam";
    notices.ask({
      title: forGood ? t("mail.erase_title") : t("mail.delete_title"),
      text: forGood ? t("mail.erase_text", { subject }) : t("mail.delete_text", { subject }),
      yes: t("common.delete"),
      act: () => {
        if (!forGood) void this.move(mail, "bin", t("mail.moved_to_bin")).catch((error: unknown) => notices.fail(error));
        else
          void this.#leave(mail, () => eraseMail([mail.id]))
            .then(() => notices.say(t("mail.erased")))
            .catch((error: unknown) => notices.fail(error));
      },
    });
  }

  /** Folds the row away, then opens the next one on the desktop. */
  async #leave(mail: MailRow, act: () => Promise<unknown>): Promise<void> {
    const at = this.rows.findIndex((row) => row.id === mail.id);
    const next = this.rows[at + 1] ?? this.rows[at - 1];
    this.leaving = new Set([...this.leaving, mail.id]);
    try {
      await Promise.all([act(), new Promise((done) => setTimeout(done, LEAVE))]);
      this.rows = this.rows.filter((row) => row.id !== mail.id);
      if (this.selected === mail.id) {
        if (screen.phone || !next) this.close();
        else void this.show(next, false);
      }
      void mailboxes.recount().catch(() => {});
    } finally {
      this.leaving = new Set([...this.leaving].filter((id) => id !== mail.id));
    }
  }
}

export const box = new Box();
