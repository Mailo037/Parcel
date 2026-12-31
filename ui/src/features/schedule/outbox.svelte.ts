import { tick } from "svelte";
import { getDraft } from "$features/compose/api";
import { getMail } from "$features/inbox/api";
import { host, type Draft, type Mail, type Outbox, type ScheduleEvent } from "$lib/api";
import { dayDistance, t } from "$lib/i18n";
import { layers } from "$lib/state/layers.svelte";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { errorText, notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";
import { listOutbox } from "./api";
import { grouped, spot, type Entry, type Group } from "./groups";

/** Time a row needs to fold away. The same as in inbox.css. */
const LEAVE = 320;
const MINUTE = 60_000;

/** The open mail. The content arrives a moment after the rest. */
interface Shown {
  entry: Entry;
  /** Of a planned mail. */
  draft: Draft | null;
  /** Of a mail without a reply, when its copy in the sent folder is known. */
  sent: Mail | null;
}

/** Everything that waits, for all mailboxes. The place decides what of it is on screen. */
class OutboxStore {
  #all = $state.raw<Outbox>({ planned: [], unanswered: [] });
  ready = $state(false);
  failed = $state(false);
  /** Moves on when the day changes, because the names of the days depend on it. */
  now = $state(Date.now());
  selected = $state<string | null>(null);
  shown = $state.raw<Shown | null>(null);
  /** On the phone the open mail covers the list. */
  reading = $state(false);
  /** Which way the last step in the list went. The open mail is exchanged in that direction. */
  way = 0;
  /** These rows fold away: they are about to leave this list, or their place in it. */
  folded = $state.raw<ReadonlySet<string>>(new Set());
  /** And these unfold, because they have just arrived there. */
  arrived = $state.raw<ReadonlySet<string>>(new Set());
  /** Mailboxes for which Parcel has said that nobody confirms a delivery. */
  readonly #told = new Set<string>();
  #turn = 0;
  #openTurn = 0;
  /** The keyboard was in the list last, not counting windows above it. */
  #inList = false;

  readonly groups: Group[] = $derived(grouped(this.of(place.account), this.now));
  readonly entries: Entry[] = $derived(this.groups.flatMap((group) => group.entries));

  of(account: string | null): Outbox {
    const mine = <T extends { account: string }>(mails: T[]) => mails.filter((mail) => account === null || mail.account === account);
    return { planned: mine(this.#all.planned), unanswered: mine(this.#all.unanswered) };
  }

  start(): void {
    host().listen((event) => {
      if (event.kind === "accounts_changed") void this.reload();
      if (event.kind === "feature" && event.name === "schedule") void this.#heard(event.data as ScheduleEvent);
    });
    document.addEventListener("focusin", ({ target }) => {
      if (target instanceof Element && !target.closest('[role="dialog"], [role="alertdialog"], [role="menu"], .toast'))
        this.#inList = target.closest(".outbox [data-key]") !== null;
    });
    setInterval(() => {
      if (dayDistance(this.now) !== 0) this.now = Date.now();
    }, MINUTE);
    void this.reload();
  }

  async #heard(event: ScheduleEvent): Promise<void> {
    void this.reload();
    if (event.kind === "sent" && event.unconfirmed && !this.#told.has(event.account)) {
      this.#told.add(event.account);
      notices.say(t("schedule.unconfirmed", { mailbox: mailboxes.get(event.account)?.name ?? "" }));
    }
    if (event.kind !== "failed" && event.kind !== "delayed") return;
    // A mail that was sent right away was in no list until now, so its name has to be asked for.
    const planned = await listOutbox().then(
      (all) => all.planned,
      () => [],
    );
    const subject = planned.find((mail) => mail.id === event.id)?.subject || t("list.no_subject");
    notices.say(t(`schedule.${event.kind}`, { subject, reason: errorText(event) }));
  }

  /** Loads the list again. Rows that leave or move fold away first, rows that arrive unfold. */
  async reload(): Promise<void> {
    const turn = ++this.#turn;
    try {
      const next = await listOutbox();
      if (turn !== this.#turn) return;
      const changed = this.ready ? moved(this.#all, next) : new Set<string>();
      this.folded = changed;
      if (this.entries.some((entry) => changed.has(entry.key))) await new Promise((done) => setTimeout(done, LEAVE));
      if (turn !== this.#turn) return;
      this.folded = new Set();
      this.arrived = changed;
      this.#replace(next);
      this.failed = false;
      await tick();
      this.arrived = new Set();
      // A row that moved to another day is drawn anew and has lost the keyboard.
      if (this.#inList && document.activeElement === document.body && layers.count === 0 && this.selected)
        rowOf(this.selected)?.focus({ preventScroll: true });
    } catch (error) {
      if (turn !== this.#turn) return;
      this.folded = new Set();
      // Rows that are there already are still good. The next event tries again.
      if (this.ready && !this.failed) return;
      this.failed = true;
      notices.fail(error);
    }
    this.ready = true;
  }

  /** Puts the new list on screen. When the open mail is gone, the desktop goes on with its neighbour. */
  #replace(next: Outbox): void {
    const at = this.entries.findIndex((entry) => entry.key === this.selected);
    this.#all = next;
    this.now = Date.now();
    if (at < 0) return;
    const same = this.entries.find((entry) => entry.key === this.selected);
    const neighbour = screen.phone ? undefined : (this.entries[at] ?? this.entries.at(-1));
    const entry = same ?? neighbour;
    if (entry) void this.open(entry);
    else this.close();
  }

  /** The desktop always has something open. */
  settle(): void {
    if (this.entries.some((entry) => entry.key === this.selected)) return;
    if (this.entries[0]) void this.open(this.entries[0]);
    else this.close();
  }

  async open(entry: Entry): Promise<void> {
    const turn = ++this.#openTurn;
    const at = (key: string | null) => this.entries.findIndex((other) => other.key === key);
    const old = at(this.selected);
    this.way = old < 0 ? 0 : Math.sign(at(entry.key) - old);
    this.selected = entry.key;
    const shown: Shown = { entry, draft: null, sent: null };
    // The page of the phone slides in right away, its text follows. The desktop fades from mail to mail.
    if (screen.phone && this.shown?.entry.key !== entry.key) this.shown = shown;
    try {
      if (entry.kind === "planned") shown.draft = await getDraft(entry.mail.id);
      else if (entry.mail.mail !== undefined) shown.sent = await getMail(entry.mail.mail);
    } catch (error) {
      if (turn === this.#openTurn) notices.fail(error);
    }
    if (turn === this.#openTurn) this.shown = { ...shown };
  }

  close(): void {
    this.#openTurn += 1;
    this.selected = null;
    this.reading = false;
  }

  step(by: 1 | -1): void {
    const entry = this.entries[this.entries.findIndex((other) => other.key === this.selected) + by];
    if (entry) void this.open(entry);
  }
}

/** The list of another mailbox can still be on its way out. */
export const rowOf = (key: string): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>(`[data-key="${key}"] .hit`)].find((hit) => !hit.closest("[inert]")) ?? null;

/** Rows that are not in both lists, or not at the same place and time. */
function moved(before: Outbox, after: Outbox): Set<string> {
  const spots = (outbox: Outbox) =>
    new Map(grouped(outbox).flatMap(({ label, entries }) => entries.map((entry) => [entry.key, `${label} ${spot(entry)}`] as const)));
  const [old, fresh] = [spots(before), spots(after)];
  return new Set([...old.keys(), ...fresh.keys()].filter((key) => old.get(key) !== fresh.get(key)));
}

export const outbox = new OutboxStore();
