import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { CallError, use, type Account, type Event, type ListMail, type Mail, type MailPage, type MailRow, type MoveMail } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { Box, box: shared } = await import("./box.svelte");
const { archiveOrReturn } = await import("./menu");

/** A small engine: mail 1 is the oldest. */
let mails: MailRow[];
let gone: Set<number>;
let broken: boolean;
let wait: Promise<void> | undefined;
let lists: ListMail[];
let moves: MoveMail[];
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
        (view === "starred" ? row.starred && row.folder !== "bin" : row.folder === view) &&
        (!unread_only || row.unread) &&
        !gone.has(row.id),
    )
    .sort((a, b) => b.id - a.id)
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
    mails = mails.map((row) => (ids.includes(row.id) ? { ...row, folder: to } : row));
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
  [gone, broken, wait, lists, moves, asked, listeners] = [new Set(), false, undefined, [], [], [], []];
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
    saveFile: async () => {},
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
  box.pick(box.rows[0]!);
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
