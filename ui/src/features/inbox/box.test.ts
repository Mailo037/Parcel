import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  CallError,
  use,
  type Account,
  type Event,
  type ListMail,
  type Mail,
  type MailPage,
  type MailRow,
  type MoveMail,
  type SnoozeMail,
} from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";
import type { Lens } from "./box.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { Box, box: shared } = await import("./box.svelte");
const { archiveOrReturn } = await import("./menu");
const { inInbox, inOrder, waits } = await import("./rows");
const { snoozeMail } = await import("./api");
const { restoreTime } = await import("./restore");

/** A small engine: mail 1 is the oldest. */
let mails: MailRow[];
let gone: Set<number>;
let broken: boolean;
let wait: Promise<void> | undefined;
let lists: ListMail[];
let moves: MoveMail[];
let snoozes: SnoozeMail[];
let asked: (string | undefined)[];
let listeners: ((event: Event) => void)[];
let box: InstanceType<typeof Box>;

const mail = (id: number, more: Partial<MailRow> = {}): MailRow => ({
  id,
  account: "studio",
  folder: "inbox",
  from: { name: "Ana", address: "ana@x.example" },
  to: [],
  subject: `Mail ${id}`,
  snippet: "",
  date: id * 1000,
  unread: true,
  starred: false,
  answered: false,
  outgoing: false,
  has_files: false,
  ...more,
});

function list({ view, unread_only, cursor, limit = 60 }: ListMail): MailPage {
  const all = mails
    .filter(
      (row) =>
        (view === "starred"
          ? row.starred && row.folder !== "bin"
          : view === "snoozed"
            ? waits(row)
            : view === "inbox"
              ? inInbox(row)
              : row.folder === view) &&
        (!unread_only || row.unread) &&
        !gone.has(row.id),
    )
    .sort(inOrder(view))
    .filter((row) => !cursor || row.id < Number(cursor));
  const page = all.slice(0, Math.min(200, limit));
  return { mails: page, next: all.length > page.length ? String(page.at(-1)!.id) : undefined };
}

const answers: Record<string, (params: never) => unknown> = {
  "mail.list": (params: ListMail) => {
    lists.push(params);
    return list(params);
  },
  "mail.get": ({ id }: { id: number }): Mail => {
    const row = mails.find((one) => one.id === id);
    if (!row || gone.has(id)) throw new CallError({ code: "not_found" });
    return { ...row, cc: [], bcc: [], reply_to: [], body: { html: null, text: "" }, files: [] } as unknown as Mail;
  },
  "mail.mark": ({ ids, ...change }: { ids: number[]; unread?: boolean; starred?: boolean }) => {
    mails = mails.map((row) => (ids.includes(row.id) ? { ...row, ...change } : row));
    return null;
  },
  "mail.move": ({ ids, to }: MoveMail) => {
    moves.push({ ids, to });
    mails = mails.map((row) => (ids.includes(row.id) ? { ...row, folder: to, snoozed: undefined } : row));
    return null;
  },
  "mail.snooze": ({ ids, until }: SnoozeMail) => {
    snoozes.push({ ids, until });
    mails = mails.map((row) => (ids.includes(row.id) ? { ...row, snoozed: until } : row));
    return null;
  },
  "mail.counts": () => [],
  "mail.refresh": (params: { account?: string }) => {
    asked.push(params.account);
    return null;
  },
};

beforeEach(async () => {
  mails = Array.from({ length: 700 }, (_, index) => mail(index + 1));
  [gone, broken, wait, lists, moves, snoozes, asked, listeners] = [new Set(), false, undefined, [], [], [], [], []];
  use({
    platform: "web",
    call: async (method, params) => {
      await wait;
      if (broken) throw new CallError({ code: "offline" });
      return answers[method]!(params as never);
    },
    listen: (listener) => {
      listeners.push(listener);
      return () => {};
    },
    openLink: async () => {},
    saveFile: () => Promise.resolve(true),
    readFile: () => Promise.resolve(new Blob()),
    saveData: () => Promise.resolve(true),
  });
  mailboxes.all = [{ id: "studio" } as Account];
  place.go("inbox");
  screen.width = 1280;
  box = new Box();
  box.start();
  await box.load();
});
afterEach(() => vi.useRealTimers());

const ids = () => box.rows.map((row) => row.id);

it("keeps a long list as long as it was", async () => {
  for (let count = 0; count < 8; count += 1) await box.more();
  expect(box.rows).toHaveLength(540);
  mails.push(mail(701));
  lists = [];
  await box.reload();
  expect(lists.map(({ limit }) => limit)).toEqual([200, 200, 140]);
  expect(ids()[0]).toBe(701);
  expect(box.rows).toHaveLength(540);
  await box.more();
  expect(ids()).toEqual(Array.from({ length: 600 }, (_, index) => 701 - index));
});

it("asks for new mail once at a time, and says when that did not work", async () => {
  vi.useFakeTimers();
  const first = box.refresh();
  void box.refresh();
  expect(box.refreshing).toBe(true);
  await vi.advanceTimersByTimeAsync(300);
  // Long enough to be seen.
  expect(box.refreshing).toBe(true);
  await vi.advanceTimersByTimeAsync(700);
  await first;
  expect(box.refreshing).toBe(false);
  expect(asked).toEqual([undefined]);

  await Promise.all([box.refresh("studio"), vi.advanceTimersByTimeAsync(1000)]);
  expect(asked).toEqual([undefined, "studio"]);

  broken = true;
  notices.toastOpen = false;
  await box.refresh();
  expect(box.refreshing).toBe(false);
  expect(notices.toastOpen).toBe(true);
});

it("says where a place lies, which mail is new, and which way the open one went", async () => {
  place.order.folders = () => ["inbox", "starred", "archive"];
  const { turn } = box;
  place.go("archive");
  // The old list stays on screen until the new one is there.
  expect(box.turn).toBe(turn);
  await box.load();
  expect(box.turn).toEqual({ way: 1 });
  place.go("inbox");
  await box.load();
  expect(box.turn).toEqual({ way: -1 });
  // Asking for less of the same place is no way at all.
  box.unreadOnly = true;
  await box.load();
  expect(box.turn).toEqual({ way: 0 });

  const list = box.turn;
  mails.push(mail(701));
  await box.reload();
  expect(box.arrived).toEqual(new Set([701]));
  mails.push(...[702, 703, 704, 705].map((id) => mail(id)));
  await box.reload();
  expect(box.arrived.size).toBe(0);
  expect(box.turn).toBe(list);

  void box.show(box.rows[4]!, false);
  void box.show(box.rows[1]!, false);
  expect(box.mailWay).toBe(-1);
  void box.show(box.rows[2]!, false);
  expect(box.mailWay).toBe(1);
});

it("never shows the mail of one folder under the name of another", async () => {
  expect(box.mail?.id).toBe(700);
  broken = true;
  place.go("archive");
  await box.load();
  expect(box.rows).toEqual([]);
  expect(box.mail).toBeNull();
  expect(box.failed).toBe(true);
});

it("closes an open mail that is gone, and follows one that moved", async () => {
  await box.show(box.rows[3]!);
  expect(box.mail?.id).toBe(697);
  mails = mails.map((row) => (row.id === 697 ? { ...row, folder: "archive" } : row));
  await box.reload();
  expect(box.mail).toMatchObject({ id: 697, folder: "archive" });

  gone.add(697);
  await box.reload();
  await vi.waitFor(() => expect(box.mail?.id).toBe(700));

  screen.width = 400;
  await box.show(box.rows[0]!);
  expect(box.reading).toBe(true);
  gone.add(700);
  await box.reload();
  expect(box.mail).toBeNull();
  expect(box.reading).toBe(false);
});

it("leaves a mail in the unread list after reading it, until the person goes elsewhere", async () => {
  box.unreadOnly = true;
  await box.load();
  await box.show(box.rows[1]!);
  await box.show(box.rows[4]!);
  mails.push(mail(701));
  await box.reload();
  expect(ids().slice(0, 7)).toEqual([701, 700, 699, 698, 697, 696, 695]);
  expect(box.rows.filter((row) => !row.unread).map((row) => row.id)).toEqual([699, 696]);
  await box.load();
  expect(ids().slice(0, 5)).toEqual([701, 700, 698, 697, 695]);
});

it("keeps up when more changes than a slow line can answer", async () => {
  vi.useFakeTimers();
  lists = [];
  for (let id = 701; id <= 720; id += 1) {
    mails.push(mail(id));
    wait = new Promise((done) => setTimeout(done, 700));
    for (const listener of listeners) listener({ kind: "mail_changed", account: "studio" });
    await vi.advanceTimersByTimeAsync(100);
  }
  expect(ids()[0]).toBeGreaterThan(700);
  await vi.advanceTimersByTimeAsync(3000);
  expect(ids()[0]).toBe(720);
  expect(lists.length).toBeLessThan(8);
});

it("shows the last place even when mail changes while somebody goes from one to the next", async () => {
  /** The next answer waits until its gate is open. */
  const gate = () => {
    let open!: () => void;
    wait = new Promise((done) => (open = done));
    return open;
  };
  const archive = gate();
  place.go("archive");
  const first = box.load();
  const again = box.reload();
  const inbox = gate();
  place.go("inbox");
  const second = box.load();
  archive();
  await first;
  wait = undefined;
  inbox();
  await Promise.all([second, again]);
  expect(box.ready).toBe(true);
  expect(ids()[0]).toBe(700);

  // The same while older mail is on its way.
  const older = gate();
  const more = box.more();
  await Promise.resolve();
  const later = box.reload();
  const last = gate();
  place.go("archive");
  const third = box.load();
  older();
  await more;
  wait = undefined;
  last();
  await Promise.all([third, later]);
  expect(box.ready).toBe(true);
});

it("says what went wrong only once", async () => {
  const say = vi.spyOn(notices, "fail");
  broken = true;
  await box.reload();
  expect(say).not.toHaveBeenCalled();
  expect(box.rows).toHaveLength(60);
});

it("moves several mails at once, and Undo takes each one back to its folder", async () => {
  screen.width = 400;
  mails = mails.map((row) => (row.id > 696 ? { ...row, starred: true, folder: row.id % 2 ? "archive" : "inbox" } : row));
  place.go("starred");
  await box.load();
  expect(ids()).toEqual([700, 699, 698, 697]);
  for (const row of box.rows.slice(1)) box.pick(row);
  expect(box.picked.map((row) => row.id)).toEqual([699, 698, 697]);

  await box.move(box.picked, "bin", "Moved");
  expect(ids()).toEqual([700]);
  expect(box.picking).toBe(false);
  notices.undo();
  await vi.waitFor(() => expect(ids()).toEqual([700, 699, 698, 697]));
  expect(mails.slice(696).map((row) => row.folder)).toEqual(["archive", "inbox", "archive", "inbox"]);
  expect(box.picking).toBe(false);
  expect(box.reading).toBe(false);
});

it("keeps starred mail in its list wherever it lies, and moves only what is not there yet", async () => {
  mails = mails.map((row) => (row.id > 698 ? { ...row, starred: true, folder: row.id === 700 ? "archive" : "inbox" } : row));
  place.go("starred");
  await box.load();
  await box.move(box.rows, "archive", "Archived");
  expect(moves).toEqual([{ ids: [699], to: "archive" }]);
  expect(box.rows.map((row) => row.folder)).toEqual(["archive", "archive"]);
});

it("brings a mail back that the engine did not want to move", async () => {
  broken = true;
  await expect(box.move(box.rows[0]!, "archive", "Archived")).rejects.toThrow();
  expect(ids()[0]).toBe(700);
  expect(box.leaving.size).toBe(0);
});

it("goes on to the next mail at once, however quickly one after the other leaves", async () => {
  expect(box.selected).toBe(700);
  const first = box.move(box.mail!, "archive", "Archived");
  expect([box.selected, box.pointed]).toEqual([699, 699]);
  await vi.waitFor(() => expect(box.mail?.id).toBe(699));
  expect(box.leaving.has(700)).toBe(true);
  const second = box.move(box.mail!, "archive", "Archived");
  expect([box.selected, box.pointed]).toEqual([698, 698]);
  await Promise.all([first, second]);
  expect(moves.map((move) => move.ids)).toEqual([[700], [699]]);
  expect(ids()[0]).toBe(698);

  // At the end of the list it goes up, over the ones that are leaving already.
  const [upper, lower, last] = box.rows.slice(-3);
  await box.show(lower!, false);
  const both = [box.move(last!, "archive", "Archived"), box.move(lower!, "archive", "Archived")];
  expect(box.selected).toBe(upper!.id);
  await Promise.all(both);
});

it("does not take a mail out of the list it just came to", async () => {
  const work = box.move(box.rows[0]!, "archive", "Archived");
  place.go("archive");
  await box.load();
  expect(ids()).toEqual([700]);
  expect(box.leaving.size).toBe(0);
  await work;
  expect(ids()).toEqual([700]);
});

it("opens a mail again that did not leave", async () => {
  await box.show(box.rows[1]!, false);
  answers["mail.move"] = vi.fn(answers["mail.move"]!).mockImplementationOnce(() => {
    throw new CallError({ code: "offline" });
  });
  const work = box.move(box.rows[1]!, "archive", "Archived");
  expect(box.selected).toBe(698);
  await expect(work).rejects.toThrow();
  await vi.waitFor(() => expect(box.mail?.id).toBe(699));
});

it("shows the last place also when mail changes while two of them load", async () => {
  vi.useFakeTimers();
  const slow = () => (wait = new Promise((done) => setTimeout(done, 300)));
  slow();
  place.go("starred");
  void box.load();
  void box.reload();
  await vi.advanceTimersByTimeAsync(200);
  slow();
  place.go("inbox");
  void box.load();
  await vi.advanceTimersByTimeAsync(5000);
  expect(box.ready).toBe(true);
  expect(ids()[0]).toBe(700);
});

it("asks before it deletes, but not when a pull can be undone", async () => {
  box.remove(box.rows.slice(0, 3));
  expect(notices.question?.title).toBe("Delete 3 mails?");
  expect(moves).toEqual([]);
  notices.answer(false);

  await box.discard(box.rows[0]!);
  expect(moves).toEqual([{ ids: [700], to: "bin" }]);

  place.go("bin");
  await box.load();
  await box.discard(box.rows[0]!);
  expect(notices.question?.title).toBe("Delete this mail for good?");
  expect(ids()).toEqual([700]);
});

it("forgets the chosen mails that somebody else took away", async () => {
  box.pick(box.rows[0]!);
  box.pick(box.rows[1]!);
  gone.add(700);
  await box.reload();
  expect(box.picked.map((row) => row.id)).toEqual([699]);
  box.pick(box.picked[0]!);
  expect(box.picking).toBe(false);
});

it("keeps a chosen mail that new mail pushed further down", async () => {
  while (box.next && box.rows.length < 120) await box.more();
  const last = box.rows.at(-1)!;
  box.pick(last);
  mails = [...mails, mail(701), mail(702), mail(703)];
  await box.reload();
  expect(box.picked.map((row) => row.id)).toEqual([last.id]);
  // One that really went away does not make it look through the whole folder.
  gone.add(last.id);
  lists = [];
  await box.reload();
  expect(box.picking).toBe(false);
  expect(lists.length).toBeLessThan(4);
});

it("folds a few rows away that are gone by themselves, and nothing that is only further down", async () => {
  vi.useFakeTimers();
  gone.add(700);
  gone.add(690);
  mails.push(mail(701));
  await box.reload();
  // Two are gone and one is new. The last ones went on to the next page, or came from there.
  expect([...box.leaving]).toEqual([700, 690]);
  expect(ids().slice(0, 3)).toEqual([701, 700, 699]);
  // Another look meanwhile does not hold it up.
  await box.reload();
  await vi.advanceTimersByTimeAsync(320);
  expect(box.leaving.size).toBe(0);
  expect(ids().slice(0, 3)).toEqual([701, 699, 698]);
  expect(ids()).not.toContain(690);

  mails.push(mail(702), mail(703));
  await box.reload();
  expect(box.leaving.size).toBe(0);
  // Nobody could follow so many.
  for (const id of [703, 702, 701, 699]) gone.add(id);
  await box.reload();
  expect(box.leaving.size).toBe(0);
  expect(ids()[0]).toBe(698);
});

it("leaves the mail open that the person reads while another one comes back", async () => {
  screen.width = 400;
  await box.load();
  await box.move(box.rows[0]!, "archive", "Archived");
  await box.show(box.rows[3]!);
  const open = box.selected;
  notices.undo();
  await vi.waitFor(() => expect(ids()[0]).toBe(700));
  expect(box.selected).toBe(open);
  expect(box.reading).toBe(true);
});

it("folds a mail away that lost its star, and gives the star back with Undo", async () => {
  screen.width = 400;
  mails = mails.map((row) => (row.id > 698 ? { ...row, starred: true } : row));
  place.go("starred");
  await box.load();
  await box.show(box.rows[0]!);
  const work = box.mark([box.rows[0]!], { starred: false });
  expect(box.leaving.has(700)).toBe(true);
  await work;
  expect(ids()).toEqual([699]);
  expect(box.mail?.id).toBe(700);
  expect(box.reading).toBe(true);
  notices.undo();
  await vi.waitFor(() => expect(ids()).toEqual([700, 699]));
  expect(box.mail?.starred).toBe(true);
});

it("leaves everything alone while a feature shows a list of its own", async () => {
  await box.load();
  await vi.waitFor(() => expect(box.mail?.id).toBe(700));
  lists.length = 0;
  place.folder = "scheduled";
  // The mail that was open is out of sight. A key must not archive or answer it.
  expect(box.aimed).toBeNull();
  box.step(1);
  await box.reload();
  expect([lists, box.selected]).toEqual([[], 700]);
});

it("archives received mail and leaves a draft and a sent mail where they are", () => {
  const move = vi.spyOn(shared, "move").mockResolvedValue();
  for (const folder of ["drafts", "sent", "inbox", "archive"] as const) archiveOrReturn(mail(1, { folder }));
  expect(move.mock.calls.map(([moved, to]) => ["folder" in moved && moved.folder, to])).toEqual([
    ["inbox", "archive"],
    ["archive", "inbox"],
  ]);
});

const HOUR = 3_600_000;
const later = (hours: number) => Date.now() + hours * HOUR;
/** What the action of the snooze feature does. */
const snooze = (some: readonly MailRow[], until: number) =>
  box.change(some, {
    text: "Back later",
    act: () =>
      snoozeMail(
        some.map(({ id }) => id),
        until,
      ),
    undo: () => restoreTime(some),
    patch: { snoozed: until },
  });
const change = (id: number, more: Partial<MailRow>) => {
  mails = mails.map((row) => (row.id === id ? { ...row, ...more } : row));
};

it("takes a mail out of the inbox that waits, and Undo ends the waiting", async () => {
  await vi.waitFor(() => expect(box.mail?.id).toBe(700));
  const until = later(5);
  const work = snooze([box.rows[0]!], until);
  expect([box.selected, box.leaving.has(700)]).toEqual([699, true]);
  await work;
  expect(ids()[0]).toBe(699);
  expect(notices.toast?.text).toBe("Back later");
  notices.undo();
  await vi.waitFor(() => expect(ids()[0]).toBe(700));
  expect(snoozes).toEqual([
    { ids: [700], until },
    { ids: [700], until: undefined },
  ]);
  await vi.waitFor(() => expect(box.mail?.id).toBe(700));
});

it("sorts the snoozed ones anew after another time, and Undo takes each one back to its own", async () => {
  const [one, two, three] = [later(1), later(2), later(3)];
  change(10, { snoozed: one });
  change(20, { snoozed: two });
  change(30, { snoozed: three });
  place.go("snoozed");
  await box.load();
  expect(ids()).toEqual([10, 20, 30]);
  const work = snooze(box.rows.slice(0, 2), later(9));
  expect([...box.leaving]).toEqual([10, 20]);
  await work;
  // They unfold where they belong now, in the order of the engine.
  expect(ids()).toEqual([30, 10, 20]);
  expect(box.arrived).toEqual(new Set([10, 20]));
  expect(box.selected).toBe(10);
  notices.undo();
  await vi.waitFor(() => expect(ids()).toEqual([10, 20, 30]));
  expect(box.rows.map((row) => row.snoozed)).toEqual([one, two, three]);
});

it("folds a snoozed mail away where it stood, also when the engine was quicker", async () => {
  change(10, { snoozed: later(1) });
  change(20, { snoozed: later(2) });
  place.go("snoozed");
  await box.load();
  const until = later(9);
  const work = snooze([box.rows[0]!], until);
  await box.reload();
  expect(ids()).toEqual([10, 20]);
  expect(box.rows[0]!.snoozed).toBeLessThan(until);
  await work;
  expect(ids()).toEqual([20, 10]);
});

it("moves a mail that waits, although it lies in the inbox already, and Undo gives it its time back", async () => {
  const until = later(5);
  for (const to of ["inbox", "archive", "bin"] as const) {
    change(10, { snoozed: until });
    [moves, snoozes] = [[], []];
    place.go("snoozed");
    await box.load();
    await box.move(box.rows[0]!, to, "Moved");
    expect(ids()).toEqual([]);
    expect(mails[9]).toMatchObject({ folder: to, snoozed: undefined });
    notices.undo();
    await vi.waitFor(() => expect(ids()).toEqual([10]));
    expect(moves.map((move) => move.to)).toEqual([to, "inbox"]);
    expect(snoozes).toEqual([{ ids: [10], until }]);
    expect(mails[9]).toMatchObject({ folder: "inbox", snoozed: until });
  }
});

it("does not wait again for a time that is over when Undo comes", async () => {
  change(10, { snoozed: Date.now() + 400 });
  place.go("snoozed");
  await box.load();
  await box.move(box.rows[0]!, "archive", "Archived");
  await new Promise((done) => setTimeout(done, 200));
  notices.undo();
  await vi.waitFor(() => expect(moves.at(-1)).toEqual({ ids: [10], to: "inbox" }));
  expect(snoozes).toEqual([]);
});

it("keeps a starred mail in its list while it waits", async () => {
  change(700, { starred: true });
  change(699, { starred: true });
  place.go("starred");
  await box.load();
  const until = later(5);
  await snooze([box.rows[0]!], until);
  expect(ids()).toEqual([700, 699]);
  expect(box.rows[0]!.snoozed).toBe(until);
  notices.undo();
  await vi.waitFor(() => expect(box.rows[0]!.snoozed).toBeUndefined());
  // Moving it to where it lies already only ends the waiting.
  await snooze([box.rows[0]!], until);
  await box.move(box.rows[0]!, "inbox", "Moved");
  expect(box.rows[0]!.snoozed).toBeUndefined();
});

it("puts a mail that came back on top, and the open one does not wait any more", async () => {
  change(10, { snoozed: later(1) });
  screen.width = 400;
  place.go("snoozed");
  await box.load();
  await box.show(box.rows[0]!);
  expect(box.mail?.snoozed).toBeDefined();
  // The engine leaves out what a mail does not have.
  mails = mails.map((row) => (row.id === 10 ? mail(10, { back: Date.now() }) : row));
  await box.reload();
  expect(box.mail?.snoozed).toBeUndefined();
  await vi.waitFor(() => expect(ids()).toEqual([]));

  place.go("inbox");
  await box.load();
  expect(ids().slice(0, 3)).toEqual([10, 700, 699]);
  // One that folds away meanwhile keeps its place among the others.
  const work = box.move(box.rows[1]!, "archive", "Archived");
  await box.reload();
  expect(ids().slice(0, 3)).toEqual([10, 700, 699]);
  await work;
});

/** The keyboard goes to the row of this mail, or away from the list. */
function hold(id: number | null): void {
  document.body.innerHTML = id === null ? `<input />` : `<article data-mail="${id}"><button></button></article>`;
  document.querySelector<HTMLElement>("input, button")!.focus();
}

it("keeps the shortcuts on the open mail when its row leaves by itself", async () => {
  place.go("archive");
  change(9, { folder: "archive" });
  change(10, { folder: "archive" });
  await box.load();
  await box.show(box.rows[0]!);
  hold(10);
  // Somebody deletes it on another device.
  change(10, { folder: "bin" });
  await box.reload();
  expect(box.pointed).toBeNull();
  hold(null);
  expect(box.aimed?.id).toBe(10);
  await vi.waitFor(() => expect(ids()).toEqual([9]));
});

describe("in another list, such as the results of a search", () => {
  const byPlace = (rows: readonly MailRow[]) => [
    { label: "Inbox", rows: rows.filter((row) => row.folder === "inbox" && !row.snoozed) },
    { label: "Snoozed", rows: rows.filter((row) => row.snoozed) },
    { label: "Archive", rows: rows.filter((row) => row.folder === "archive" && !row.snoozed) },
  ];
  const lens = (): Lens => ({
    title: "Results",
    empty: "",
    marks: [],
    fetch: async () => ({ mails: mails.filter((row) => row.id <= 3 && row.folder !== "bin" && !gone.has(row.id)).reverse() }),
    groups: byPlace,
    leaves: ({ folder }) => folder === "bin",
  });

  it("moves a mail that waits to its new group, and Undo takes it back", async () => {
    box.lens = lens();
    await box.load();
    expect([box.shown, ids()]).toEqual([undefined, [3, 2, 1]]);
    const until = later(5);
    const work = snooze([box.rows[1]!], until);
    // It folds away at its old place and unfolds at the new one.
    expect(box.leaving).toEqual(new Set([2]));
    await work;
    expect(box.arrived).toEqual(new Set([2]));
    expect(box.lens!.groups!(box.rows).map((group) => group.rows.map(({ id }) => id))).toEqual([[3, 1], [2], []]);
    notices.undo();
    await vi.waitFor(() => expect(box.rows[1]!.snoozed).toBeUndefined());
    await box.move(box.rows[1]!, "archive", "Archived");
    expect(box.rows[1]!.folder).toBe("archive");
    await box.move(box.rows[1]!, "bin", "Moved to the bin");
    expect(ids()).toEqual([3, 1]);
    box.lens = null;
  });

  it("leaves a mail alone that waits longer, because it stays in its group", async () => {
    box.lens = lens();
    change(2, { snoozed: later(1) });
    await box.load();
    const until = later(5);
    const work = snooze([box.rows[1]!], until);
    expect(box.leaving.size).toBe(0);
    await work;
    expect(box.rows[1]!.snoozed).toBe(until);
    expect(box.arrived.size).toBe(0);
    box.lens = null;
  });

  it("gives the keyboard back to a mail in its new group, unless somebody went on", async () => {
    box.lens = lens();
    await box.load();
    hold(3);
    await box.move(box.rows[0]!, "archive", "Archived");
    expect([box.held, box.pointed]).toEqual([3, null]);
    box.held = null;
    hold(2);
    const work = box.move(box.rows[1]!, "archive", "Archived");
    // The search field, for example.
    hold(null);
    await work;
    expect([box.held, box.pointed]).toEqual([null, null]);
    box.lens = null;
  });

  it("leaves the answer to the next search alone when a row folds away", async () => {
    box.lens = lens();
    await box.load();
    const work = box.move(box.rows[0]!, "bin", "Moved to the bin");
    box.lens = { ...lens(), fetch: async () => ({ mails: [mail(3), mail(2)] }) };
    await box.load();
    await work;
    expect(ids()).toEqual([3, 2]);
    box.lens = null;
  });
});
