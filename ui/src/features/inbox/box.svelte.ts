import type { Component } from "svelte";
import { CallError, host, type FolderRole, type Mail, type MailPage, type MailRow, type View } from "$lib/api";
import { dayDistance, t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";
import { features, folder } from "$features";
import { eraseMail, getMail, listMail, markMail, moveMail, refreshMail } from "./api";
import { restore } from "./restore";
import { inOrder, waits, type Group } from "./rows";

/** Time a row needs to fold away. The same as in inbox.css. */
const LEAVE = 320;
/** So much new mail unfolds between the rows. With more at once, nobody could follow it. */
const UNFOLD = 3;
/** The least time that a person sees Parcel look for new mail. */
const SEEN = 700;
const MINUTE = 60_000;
const PAGE = 60;
/** The engine gives at most this many rows at once. */
const MOST = 200;

type Mails = MailRow | readonly MailRow[];
/** What decides in which list a mail stands. */
export type Whereabouts = Pick<MailRow, "folder" | "snoozed">;

/**
 * Another list in place of the folder, such as the results of a search. Everything that can happen to a mail works
 * there too. A new lens loads the list anew.
 */
export interface Lens {
  /** Above the list on the desktop. */
  title: string;
  /** Below the rows when there are none. */
  empty: string;
  /** Words to mark in the rows. */
  marks: readonly string[];
  fetch: (cursor: string | undefined, limit: number) => Promise<MailPage>;
  /** Groups of rows other than the days. */
  groups?: (rows: readonly MailRow[]) => Group[];
  /** Stands above the rows, for example filters. */
  Head?: Component;
  /** Mail that lies there from now on is not in the list any more. */
  leaves: (mail: Whereabouts) => boolean;
}
const many = (mails: Mails): readonly MailRow[] => ("id" in mails ? [mails] : mails);

/** Something that happens to mail and can be taken back. */
export interface Change {
  /** Says what happened, beside "Undo". */
  text: string;
  act: () => Promise<unknown>;
  undo: () => Promise<unknown>;
  /** What is different about the mail afterwards. It also tells whether the mail still belongs to the list. */
  patch: Partial<MailRow>;
}

/** The list on screen, the mail that is open, and everything that can happen to a mail. */
export class Box {
  rows = $state.raw<MailRow[]>([]);
  /** The folder that `rows` are from, undefined for a lens. The person can be on the way to the next one already. */
  shown = $state<View | undefined>("inbox");
  /** Moves on when the day changes, because the names of the days depend on it. */
  now = $state(Date.now());
  next = $state<string | undefined>();
  unreadOnly = $state(false);
  /** Set by another feature, see `Lens`. */
  lens = $state.raw<Lens | null>(null);
  /** The list in `rows` belongs to the place where the person is now. */
  ready = $state(false);
  /** New with every place, and where that place lies seen from the one before. The list on screen is exchanged with it. */
  turn = $state.raw<{ way: number }>({ way: 0 });
  /** The same for the open mail: 1 when it stands below the one before. */
  mailWay = 0;
  /** What just came into the list. It unfolds there. */
  arrived = $state.raw<ReadonlySet<number>>(new Set());
  failed = $state(false);
  selected = $state<number | null>(null);
  mail = $state.raw<Mail | null>(null);
  /** On the phone the open mail covers the list. */
  reading = $state(false);
  leaving = $state.raw<ReadonlySet<number>>(new Set());
  /** Somebody asked for new mail and the providers have not answered yet. */
  refreshing = $state(false);
  /** The row that a shortcut chose. The list scrolls there and gives it the keyboard. */
  pointed = $state<number | null>(null);
  /** The row that had the keyboard before it got another place. It gets it back, but the list stays where it is. */
  held = $state<number | null>(null);
  /** Several mails that the person chose on the phone, to do the same with all of them. */
  picks = $state.raw<ReadonlySet<number>>(new Set());
  readonly picked = $derived(this.rows.filter((row) => this.picks.has(row.id)));
  readonly picking = $derived(this.picked.length > 0);
  /** Read while only unread mail is shown. It stays until the person goes elsewhere, so that no row moves under the pointer. */
  #read = new Set<number>();
  #turn = 0;
  #at = "";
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
    return !this.lens && folder(place.folder).List !== undefined;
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
    setInterval(() => {
      if (dayDistance(this.now) !== 0) this.now = Date.now();
    }, MINUTE);
  }

  /** Another feature shows its own list now. The mail from before must not come up again under the name of the next folder. */
  leave(): void {
    this.#turn += 1;
    this.#at = "";
    this.ready = false;
    this.rows = [];
    this.next = undefined;
    this.pickNone();
  }

  /** Loads the list for the place where the person is. Older answers that come late are dropped. */
  load(): Promise<void> {
    return (this.#loading = this.#load());
  }

  async #load(): Promise<void> {
    const turn = ++this.#turn;
    const shown = this.lens ? undefined : this.view;
    const at = `${shown ?? "lens"} ${place.account}`;
    // A search changes in place, the list does not come from anywhere.
    const way = at === this.#at || this.lens ? 0 : place.way;
    this.#at = at;
    this.ready = false;
    this.#read.clear();
    this.pickNone();
    try {
      const page = await this.#fetch(turn, PAGE);
      if (!page) return;
      this.rows = page.mails;
      this.shown = shown;
      this.now = Date.now();
      this.next = page.next;
      this.failed = false;
      this.arrived = new Set();
      this.leaving = new Set();
      this.turn = { way };
      if (!screen.phone) {
        const first = this.rows.find((row) => row.id === this.selected) ?? this.rows[0];
        if (!first) this.close();
        else if (first.id !== this.mail?.id) void this.show(first, false);
      }
    } catch (error) {
      if (turn !== this.#turn) return;
      // The mail of the last place must not stand under the name of this one.
      this.rows = [];
      this.shown = shown;
      this.next = undefined;
      this.turn = { way };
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
    const order = inOrder(this.lens ? undefined : this.view);
    let cursor: string | undefined;
    let last: MailRow | undefined;
    // New mail pushes the old one down. A chosen mail that only went further down is still chosen.
    const awaited = () => last !== undefined && this.picked.some((row) => !rows.has(row.id) && order(last!, row) <= 0);
    do {
      const page = await this.#page(cursor, rows.size < wanted ? Math.min(MOST, wanted - rows.size) : PAGE);
      if (turn !== this.#turn) return null;
      for (const row of page.mails) rows.set(row.id, row);
      cursor = page.next;
      last = page.mails.at(-1);
    } while (cursor && (rows.size < wanted || awaited()));
    return { mails: [...rows.values()], next: cursor };
  }

  #page(cursor: string | undefined, limit: number): Promise<MailPage> {
    if (this.lens) return this.lens.fetch(cursor, limit);
    return listMail({ view: this.view, account: place.account ?? undefined, unread_only: this.unreadOnly, cursor, limit });
  }

  /** The same place again. One at a time, and once more for what changes meanwhile, so that a slow line keeps up. */
  reload(): Promise<void> {
    this.#stale = true;
    return (this.#reloading ??= this.#catchUp().finally(() => (this.#reloading = undefined)));
  }

  async #catchUp(): Promise<void> {
    while (this.#stale) {
      this.#stale = false;
      // The person can go on to other places meanwhile. Only the last one counts.
      for (let loading; loading !== this.#loading; await this.#growing) await (loading = this.#loading);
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
      const old = new Set(this.rows.map((row) => row.id));
      const fresh = page.mails.filter((row) => !old.has(row.id));
      this.arrived = new Set(old.size > 0 && fresh.length <= UNFOLD ? fresh.map((row) => row.id) : []);
      this.#letGo(page);
      this.rows = this.#withStaying(page.mails);
      this.now = Date.now();
      this.next = page.next;
      this.failed = false;
      this.picks = new Set(this.picked.map((row) => row.id));
      await this.#follow();
    } catch {
      // The old rows are still good. The next event tries again.
    }
  }

  /**
   * Mail also leaves by itself, for example when its time to come back is there. A few such rows fold away like the others.
   * Nobody asked for it, so the keyboard does not go on to a mail that is not open.
   */
  #letGo({ mails, next }: MailPage): void {
    const there = new Set(mails.map(({ id }) => id));
    const last = mails.at(-1);
    const order = inOrder(this.shown);
    /** With more on the next page, a row below the last one is only further down. */
    const isGone = (row: MailRow) => !there.has(row.id) && (!next || !last || order(row, last) < 0);
    const gone = this.rows.filter((row) => isGone(row) && !this.leaving.has(row.id) && !this.#read.has(row.id));
    if (gone.length === 0 || gone.length > UNFOLD) return;
    const ids = new Set(gone.map(({ id }) => id));
    this.#unpick(ids);
    void this.#fold(ids, () => Promise.resolve(), null);
  }

  /**
   * The fresh rows, and those that only leave when the person is done with them: just read, or folding away.
   * What folds away does it where it stood, also when it has another place in the fresh list.
   */
  #withStaying(fresh: MailRow[]): MailRow[] {
    const there = new Set(fresh.map((row) => row.id));
    const stays = ({ id, account }: MailRow) =>
      this.leaving.has(id) || (!there.has(id) && this.#read.has(id) && mailboxes.get(account) !== undefined);
    const staying = this.rows.filter(stays);
    if (staying.length === 0) return fresh;
    return [...fresh.filter(({ id }) => !this.leaving.has(id)), ...staying].sort(inOrder(this.shown));
  }

  /** The open mail follows what happened to it elsewhere. One that is gone for good closes. */
  async #follow(): Promise<void> {
    const open = this.mail;
    if (!open || open.id !== this.selected) return;
    const staying = this.rows.filter(({ id }) => !this.leaving.has(id));
    const row = staying.find(({ id }) => id === open.id);
    if (row) {
      // The engine leaves out what is over, such as the time of a mail that came back.
      this.mail = { ...open, snoozed: undefined, back: undefined, ...row };
      return;
    }
    try {
      const mail = await getMail(open.id);
      if (this.mail === open) this.mail = mail;
    } catch (error) {
      if (this.mail !== open || CallError.from(error).code !== "not_found") return;
      if (staying[0] && !screen.phone) void this.show(staying[0], false);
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
      const page = await this.#page(this.next, PAGE);
      if (turn !== this.#turn) return;
      const known = new Set(this.rows.map((row) => row.id));
      this.rows = [...this.rows, ...page.mails.filter((row) => !known.has(row.id))];
      this.next = page.next;
    } catch (error) {
      notices.fail(error);
    }
  }

  /** Asks the providers for new mail now. */
  async refresh(account = place.account): Promise<void> {
    if (this.refreshing) return;
    this.refreshing = true;
    try {
      // An answer that is there at once would only make the sign flicker.
      await Promise.all([refreshMail(account ?? undefined), new Promise((done) => setTimeout(done, SEEN))]);
    } catch (error) {
      notices.fail(error);
    } finally {
      this.refreshing = false;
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
    const at = (id: number | null) => this.rows.findIndex((other) => other.id === id);
    const old = at(this.selected);
    this.mailWay = old < 0 ? 0 : Math.sign(at(row.id) - old);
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

  /** Adds a mail to the chosen ones or takes it out again. */
  pick(mail: MailRow): void {
    const picks = new Set(this.picks);
    if (!picks.delete(mail.id)) picks.add(mail.id);
    this.picks = picks;
  }

  pickNone(): void {
    this.picks = new Set();
  }

  #unpick(ids: ReadonlySet<number>): void {
    this.picks = new Set([...this.picks].filter((id) => !ids.has(id)));
  }

  close(): void {
    this.#openTurn += 1;
    this.selected = null;
    this.mail = null;
    this.reading = false;
  }

  /** The row with the keyboard on it. */
  get #keyed(): MailRow | null {
    const id = Number(document.activeElement?.closest<HTMLElement>("[data-mail]")?.dataset.mail);
    return this.rows.find((row) => row.id === id) ?? null;
  }

  /** What a shortcut means: the row with the keyboard on it, or else the open mail. */
  get aimed(): MailRow | null {
    if (this.#hidden) return null;
    return this.#keyed ?? this.mail;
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
    // Without its star a mail is gone from the starred ones. An open one stays open.
    const goes = !this.lens && this.view === "starred" && change.starred === false;
    this.#patch(ids, change);
    try {
      if (goes) {
        await this.#fold(new Set(ids), () => markMail(ids, change), this.#keyed);
        notices.say(t("mail.star_removed"), () => void this.mark(mails, { starred: true }).then(() => this.reload()));
      } else await markMail(ids, change);
      void mailboxes.recount().catch(() => {});
    } catch (error) {
      for (const mail of mails) this.#patch([mail.id], { unread: mail.unread, starred: mail.starred });
      notices.fail(error);
    }
  }

  /** Mail that lies there from now on is not in this list any more. Starred mail keeps its star wherever it lies. */
  leaves(mail: Whereabouts): boolean {
    if (this.lens) return this.lens.leaves(mail);
    if (this.view === "starred") return mail.folder === "bin" || mail.folder === "spam";
    return this.view !== "snoozed" || !waits(mail);
  }

  /** Snoozed mail does not wait any more afterwards, so for that one also the folder that it is in is another place. */
  async move(mails: Mails, to: FolderRole, text: string): Promise<void> {
    const moved = many(mails).filter((mail) => mail.folder !== to || waits(mail));
    const ids = moved.map((mail) => mail.id);
    await this.change(moved, {
      text,
      act: () => moveMail(ids, to),
      undo: () => restore(moved),
      patch: { folder: to, snoozed: undefined },
    });
  }

  /**
   * Does something to mail and says so, with a way back. Mail that leaves this list folds away, and the desktop opens
   * the next one meanwhile. What several mails were chosen for is done with then.
   */
  async change(mails: readonly MailRow[], { text, act, undo, patch }: Change): Promise<void> {
    const ids = mails.map((mail) => mail.id);
    const wasOpen = !screen.phone && ids.length === 1 && this.selected === ids[0];
    this.#unpick(new Set(ids));
    // The same happens to all of them, so they go together or not at all.
    if (mails.every((mail) => this.leaves({ ...mail, ...patch }))) await this.#leave(mails, act);
    else await this.#stay(ids, act, () => patch);
    const openNow = this.selected;
    const before = new Map(mails.map(({ id, folder, snoozed }) => [id, { folder, snoozed }]));
    notices.say(text, () => {
      void this.#stay(ids, undo, (id) => before.get(id)!)
        .then(() => this.reload())
        .then(() => {
          // The person can be in another folder by now, or read another mail. That one stays open.
          const still = wasOpen && this.selected === openNow;
          if (still && this.rows.some((row) => row.id === ids[0])) void this.show(mails[0]!, false);
        })
        .catch((error: unknown) => notices.fail(error));
    });
  }

  /**
   * Mail that may stay in this list. What gets another place among the snoozed ones, or another group in a lens, folds
   * away at the old place and unfolds at the new one.
   */
  async #stay(ids: readonly number[], act: () => Promise<unknown>, patch: (id: number) => Partial<MailRow>): Promise<void> {
    const spot = (row: MailRow) =>
      this.shown === "snoozed" ? row.snoozed : this.lens?.groups?.([row]).find((group) => group.rows.length > 0)?.label;
    const moves = (row: MailRow) => ids.includes(row.id) && spot(row) !== spot({ ...row, ...patch(row.id) });
    const here = new Set(this.rows.filter(moves).map(({ id }) => id));
    const change = () => {
      for (const id of ids) this.#patch([id], patch(id));
    };
    if (here.size === 0) {
      await act();
      change();
      return;
    }
    await this.#fold(here, act, null, () => {
      // Somebody quick may be elsewhere by now, for example in the search field.
      const keyed = this.#keyed;
      change();
      this.arrived = here;
      this.rows = this.rows.filter((row) => !here.has(row.id) || !this.leaves(row)).sort(inOrder(this.shown));
      if (keyed && here.has(keyed.id)) this.held = keyed.id;
    });
  }

  /** In the bin and in the spam, deleting cannot be taken back. */
  forGood(mails: readonly MailRow[]): boolean {
    return mails.every((mail) => mail.folder === "bin" || mail.folder === "spam");
  }

  /** Asks, then deletes. */
  remove(mails: Mails): void {
    const all = many(mails);
    const n = all.length;
    const subject = all[0]?.subject || t("list.no_subject");
    const forGood = this.forGood(all);
    const title = forGood ? t("mail.erase_title") : t("mail.delete_title");
    const text = forGood ? t("mail.erase_text", { subject }) : t("mail.delete_text", { subject });
    notices.ask({
      title: n === 1 ? title : forGood ? t("mail.erase_many", { n }) : t("mail.delete_many", { n }),
      text: n === 1 ? text : forGood ? t("mail.erase_many_text") : t("mail.delete_many_text"),
      yes: t("common.delete"),
      act: () => {
        const work = forGood
          ? this.#leave(all, () => eraseMail(all.map((mail) => mail.id))).then(() =>
              notices.say(n === 1 ? t("mail.erased") : t("mail.erased_many", { n })),
            )
          : this.move(all, "bin", t("mail.moved_to_bin"));
        void work.catch((error: unknown) => notices.fail(error));
      },
    });
  }

  /** Deletes without a question when Undo can bring the mail back. */
  async discard(mail: MailRow): Promise<void> {
    if (this.forGood([mail])) this.remove(mail);
    else await this.move(mail, "bin", t("mail.moved_to_bin")).catch((error: unknown) => notices.fail(error));
  }

  /** The row next to those that go, without the ones that are on their way already. */
  #nextTo(ids: ReadonlySet<number>): MailRow | undefined {
    const stays = ({ id }: MailRow) => !ids.has(id) && !this.leaving.has(id);
    const at = this.rows.findIndex((row) => ids.has(row.id));
    return this.rows.slice(at + 1).find(stays) ?? this.rows.slice(0, Math.max(0, at)).findLast(stays);
  }

  /** Folds rows away while `act` runs, and brings them back when it fails. In the end they are gone, if `then` does nothing else. */
  async #fold(
    ids: ReadonlySet<number>,
    act: () => Promise<unknown>,
    aimed: MailRow | null,
    then = () => void (this.rows = this.rows.filter((row) => !ids.has(row.id))),
  ): Promise<void> {
    // The keyboard goes on at once. Somebody quick already means the next row.
    const next = this.#nextTo(ids);
    if (next && ids.has(aimed?.id ?? 0)) this.pointed = next.id;
    this.leaving = new Set([...this.leaving, ...ids]);
    const { turn, lens } = this;
    try {
      await Promise.all([act(), new Promise((done) => setTimeout(done, LEAVE))]);
      for (const id of ids) this.#read.delete(id);
      // The person can be where the mail went by now, or the list has the answer to another search. There it stays.
      if (turn === this.turn && lens === this.lens) then();
    } finally {
      this.leaving = new Set([...this.leaving].filter((id) => !ids.has(id)));
      this.#unpick(ids);
    }
  }

  /** Mail goes somewhere else. The desktop opens the next one meanwhile. */
  async #leave(mails: readonly MailRow[], act: () => Promise<unknown>): Promise<void> {
    const ids = new Set(mails.map((mail) => mail.id));
    const { aimed } = this;
    const open = mails.find((mail) => mail.id === this.selected);
    const next = screen.phone ? undefined : this.#nextTo(ids);
    if (open) {
      if (next) void this.show(next, false);
      else this.close();
    }
    const then = this.selected;
    try {
      await this.#fold(ids, act, aimed);
    } catch (error) {
      // It is still there. Whoever did not go on meanwhile gets it back.
      if (open && this.selected === then) void this.show(open, false);
      throw error;
    }
    void mailboxes.recount().catch(() => {});
  }
}

export const box = new Box();
