import { CallError, host, type FolderRole, type Mail, type MailPage, type MailRow, type View } from "$lib/api";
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
/** The engine gives at most this many rows at once. */
const MOST = 200;

/** The list on screen, the mail that is open, and everything that can happen to a mail. */
export class Box {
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
  /** The row that a shortcut chose. The list scrolls there and gives it the keyboard. */
  pointed = $state<number | null>(null);
  /** Read while only unread mail is shown. It stays until the person goes elsewhere, so that no row moves under the pointer. */
  #read = new Set<number>();
  #turn = 0;
  #openTurn = 0;
  #soon: ReturnType<typeof setTimeout> | undefined;
  #loading: Promise<void> = Promise.resolve();
  #reloading: Promise<void> | undefined;
  /** Something changed since the last look. */
  #stale = false;
  #growing: Promise<void> | undefined;

  get view(): View {
    return place.folder as View;
  }

  /** A folder of another feature brings its own list. Nothing of this one is on screen then. */
  get #hidden(): boolean {
    return folder(place.folder).List !== undefined;
  }

  start(): void {
    host().listen((event) => {
      if (event.kind !== "mail_changed" && event.kind !== "accounts_changed") return;
      if (event.kind === "mail_changed" && place.account && event.account !== place.account) return;
      // A sync reports many changes in a row. One reload is enough for all of them.
      this.#soon ??= setTimeout(() => {
        this.#soon = undefined;
        void this.reload();
      }, 150);
    });
  }

  /** Loads the list for the place where the person is. Older answers that come late are dropped. */
  load(): Promise<void> {
    return (this.#loading = this.#load());
  }

  async #load(): Promise<void> {
    const turn = ++this.#turn;
    this.ready = false;
    this.#read.clear();
    try {
      const page = await this.#fetch(turn, PAGE);
      if (!page) return;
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
      // The mail of the last place must not stand under the name of this one.
      this.rows = [];
      this.next = undefined;
      this.close();
      this.failed = true;
      notices.fail(error);
    } finally {
      if (turn === this.#turn) this.ready = true;
    }
  }

  /** The first rows of the place where the person is. Null when they went on before all of them came. */
  async #fetch(turn: number, wanted: number): Promise<MailPage | null> {
    const rows = new Map<number, MailRow>();
    let cursor: string | undefined;
    do {
      const page = await listMail({
        view: this.view,
        account: place.account ?? undefined,
        unread_only: this.unreadOnly,
        cursor,
        limit: Math.min(MOST, wanted - rows.size),
      });
      if (turn !== this.#turn) return null;
      for (const row of page.mails) rows.set(row.id, row);
      cursor = page.next;
    } while (cursor && rows.size < wanted);
    return { mails: [...rows.values()], next: cursor };
  }

  /** The same place again. One at a time, and once more for what changes meanwhile, so that a slow line keeps up. */
  reload(): Promise<void> {
    this.#stale = true;
    return (this.#reloading ??= this.#catchUp().finally(() => (this.#reloading = undefined)));
  }

  async #catchUp(): Promise<void> {
    while (this.#stale) {
      this.#stale = false;
      await this.#loading;
      await this.#growing;
      await this.#renew();
    }
  }

  /** With as many rows as before, so that the list does not jump. */
  async #renew(): Promise<void> {
    if (this.#hidden) return;
    const turn = ++this.#turn;
    try {
      const page = await this.#fetch(turn, Math.max(PAGE, this.rows.length));
      if (!page) return;
      this.rows = this.#withStaying(page.mails);
      this.next = page.next;
      this.failed = false;
      await this.#follow();
    } catch {
      // The old rows are still good. The next event tries again.
    }
  }

  /** The fresh rows, and those that only leave when the person is done with them: just read, or folding away. */
  #withStaying(fresh: MailRow[]): MailRow[] {
    const there = new Set(fresh.map((row) => row.id));
    const stays = ({ id, account }: MailRow) =>
      !there.has(id) && (this.leaving.has(id) || (this.#read.has(id) && mailboxes.get(account) !== undefined));
    const staying = this.rows.filter(stays);
    return staying.length > 0 ? [...fresh, ...staying].sort((a, b) => b.date - a.date || b.id - a.id) : fresh;
  }

  /** The open mail follows what happened to it elsewhere. One that is gone for good closes. */
  async #follow(): Promise<void> {
    const open = this.mail;
    if (!open || open.id !== this.selected) return;
    const row = this.rows.find(({ id }) => id === open.id);
    if (row) {
      this.mail = { ...open, ...row };
      return;
    }
    try {
      const mail = await getMail(open.id);
      if (this.mail === open) this.mail = mail;
    } catch (error) {
      if (this.mail !== open || CallError.from(error).code !== "not_found") return;
      if (this.rows[0] && !screen.phone) void this.show(this.rows[0], false);
      else this.close();
    }
  }

  /** Older mail below the last row. */
  async more(): Promise<void> {
    while (this.#reloading) await this.#reloading;
    await (this.#growing ??= this.#grow().finally(() => (this.#growing = undefined)));
  }

  async #grow(): Promise<void> {
    if (!this.next) return;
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
    }
  }

  async refresh(): Promise<void> {
    try {
      await refreshMail(place.account ?? undefined);
    } catch (error) {
      notices.fail(error);
    }
  }

  /** The person clicked a mail. False when a feature does something else with it than show it. */
  async open(row: MailRow): Promise<boolean> {
    if (features.some((feature) => feature.openMail?.(row))) return false;
    await this.show(row);
    return true;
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

  /** What a shortcut means: the row with the keyboard on it, or else the open mail. */
  get aimed(): MailRow | null {
    if (this.#hidden) return null;
    const id = Number(document.activeElement?.closest<HTMLElement>("[data-mail]")?.dataset.mail);
    return this.rows.find((row) => row.id === id) ?? this.mail;
  }

  step(by: 1 | -1): void {
    if (this.#hidden) return;
    const from = this.aimed?.id ?? this.selected;
    const row = this.rows[this.rows.findIndex(({ id }) => id === from) + by];
    if (!row) return;
    this.pointed = row.id;
    void this.show(row);
  }

  #patch(ids: number[], change: Partial<MailRow>): void {
    this.rows = this.rows.map((row) => (ids.includes(row.id) ? { ...row, ...change } : row));
    if (this.mail && ids.includes(this.mail.id)) this.mail = { ...this.mail, ...change };
  }

  /** Changes show at once. When the engine refuses, the old state comes back. */
  async mark(mails: MailRow[], change: { unread?: boolean; starred?: boolean }): Promise<void> {
    const ids = mails.map((mail) => mail.id);
    if (this.unreadOnly && change.unread === false) for (const id of ids) this.#read.add(id);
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
        // The person can be in another folder by now. The mail stays closed there.
        .then(() => this.rows.some((row) => row.id === mail.id) && void this.show(mail, false))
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
      const aimed = this.aimed?.id === mail.id;
      this.#read.delete(mail.id);
      this.rows = this.rows.filter((row) => row.id !== mail.id);
      if (aimed && next) this.pointed = next.id;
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
