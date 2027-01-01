import { beforeEach, describe, expect, it, vi } from "vitest";
import { CallError, host, use, type Account, type Bridge, type Event, type Outbox, type Planned, type ScheduleEvent } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { edit, remove, sendNow } from "./actions";
import { outbox } from "./outbox.svelte";

vi.mock("$features/compose", () => ({ resume: vi.fn(), write: vi.fn() }));

const SOON = Date.now() + 3_600_000;
const mail = (id: number, extra: Partial<Planned> = {}): Planned => ({
  id,
  account: "a",
  to: [],
  subject: `Mail ${id}`,
  snippet: "",
  has_files: false,
  send_at: SOON + id,
  state: { kind: "waiting" },
  ...extra,
});

let list: Outbox;
let tell: (event: Event) => void;
const calls: [string, unknown][] = [];
const say = (data: ScheduleEvent) => tell({ kind: "feature", name: "schedule", data });
const shown = () => outbox.entries.map((entry) => entry.mail.id);

const engine: Bridge = {
  platform: "web",
  listen: (listener) => {
    tell = listener;
    return () => {};
  },
  call: (method, params) => {
    calls.push([method, params]);
    if (method === "schedule.list") return Promise.resolve(structuredClone(list));
    if (method === "compose.get") return Promise.resolve({ id: (params as { id: number }).id });
    return Promise.resolve(null);
  },
  openLink: () => Promise.resolve(),
  saveFile: () => Promise.resolve(true),
  readFile: () => Promise.resolve(new Blob()),
  saveData: () => Promise.resolve(true),
};
use(engine);

beforeEach(async () => {
  list = { planned: [mail(1), mail(2, { account: "b" }), mail(3)], unanswered: [] };
  place.only(null);
  outbox.close();
  if (outbox.ready) say({ kind: "changed" });
  else outbox.start();
  await vi.waitFor(() => expect(shown()).toEqual([1, 2, 3]));
  await vi.waitFor(() => expect(outbox.folded.size).toBe(0));
  calls.length = 0;
});

describe("the outbox", () => {
  it("shows the mail of one mailbox and counts all of it", () => {
    place.only("a");
    expect(shown()).toEqual([1, 3]);
    expect(outbox.of("b").planned.length).toBe(1);
  });

  it("asks again when something changed, and folds the row that leaves", async () => {
    list = { ...list, planned: [mail(1), mail(3)] };
    say({ kind: "sent", id: 2, account: "b", unconfirmed: false });
    await vi.waitFor(() => expect([...outbox.folded]).toEqual(["planned-2"]));
    expect(shown()).toEqual([1, 2, 3]);
    await vi.waitFor(() => expect(shown()).toEqual([1, 3]));
    await vi.waitFor(() => expect(outbox.folded.size).toBe(0));
  });

  it("does not ask for the news of other features", () => {
    tell({ kind: "feature", name: "search", data: null });
    tell({ kind: "mail_changed", account: "a" });
    expect(calls).toEqual([]);
    tell({ kind: "accounts_changed" });
    expect(calls.map(([method]) => method)).toEqual(["schedule.list"]);
  });

  it("opens the neighbour when the open mail leaves", async () => {
    await outbox.open(outbox.entries[1]!);
    list = { ...list, planned: [mail(1), mail(3)] };
    say({ kind: "sent", id: 2, account: "b", unconfirmed: false });
    await vi.waitFor(() => expect(outbox.shown?.entry.mail.id).toBe(3));
    list = { ...list, planned: [mail(1)] };
    say({ kind: "changed" });
    await vi.waitFor(() => expect(outbox.selected).toBe("planned-1"));
  });

  it("names a mail that could not leave", async () => {
    list.planned.unshift(mail(9, { state: { kind: "failed", code: "send_refused", refused: [] } }));
    say({ kind: "failed", id: 9, account: "a", code: "send_refused" });
    await vi.waitFor(() => expect(notices.toast.text).toBe("“Mail 9” could not leave. Your provider refused this mail"));
    await vi.waitFor(() => expect(outbox.groups[0]).toMatchObject({ label: "Needs you", entries: [{ mail: { id: 9 } }] }));
  });

  it("says that a mail is late, and only once that nobody confirms a delivery", async () => {
    mailboxes.all = [{ id: "a", name: "Mailbox a" } as Account];
    say({ kind: "delayed", id: 1, account: "a", code: "offline" });
    await vi.waitFor(() => expect(notices.toast.text).toBe("“Mail 1” leaves later. No connection. Check your internet"));
    say({ kind: "sent", id: 1, account: "a", unconfirmed: true });
    expect(notices.toast.text).toBe("Outlook took the mail from Mailbox a, but does not confirm the delivery");
    notices.say("");
    say({ kind: "sent", id: 2, account: "a", unconfirmed: true });
    expect(notices.toast.text).toBe("");
  });

  it("keeps the rows when an answer fails", async () => {
    list = { ...list, planned: [mail(1)] };
    say({ kind: "changed" });
    await vi.waitFor(() => expect(outbox.folded.size).toBe(2));
    vi.spyOn(host(), "call").mockRejectedValueOnce(new CallError({ code: "offline" }));
    await outbox.reload();
    expect([shown(), outbox.folded.size]).toEqual([[1, 2, 3], 0]);
  });
});

describe("what happens to a mail", () => {
  const changes = () => calls.filter(([method]) => method.startsWith("schedule.") && method !== "schedule.list");
  const undone = async (count: number) => {
    await vi.waitFor(() => expect(notices.toast.undo).not.toBeNull());
    notices.undo();
    await vi.waitFor(() => expect(changes().length).toBe(count));
  };

  beforeEach(() => {
    notices.toast = { text: "", undo: null };
    mailboxes.all = [];
  });

  it("goes back to its old time", async () => {
    sendNow(mail(1));
    await undone(2);
    expect(changes()).toEqual([
      ["schedule.add", { id: 1 }],
      ["schedule.add", { id: 1, at: SOON + 1 }],
    ]);
  });

  it("comes back paused when it waited for the person or its time is over", async () => {
    const failed = mail(1, { state: { kind: "failed", code: "offline", refused: [] } });
    const over = mail(1, { send_at: Date.now() - 1 });
    for (const [waited, again] of [
      [failed, { id: 1, at: SOON + 1 }],
      [over, { id: 1 }],
    ] as const) {
      calls.length = 0;
      notices.toast = { text: "", undo: null };
      remove(waited);
      notices.answer(true);
      await undone(3);
      expect(changes()).toEqual([
        ["schedule.remove", { id: 1 }],
        ["schedule.add", again],
        ["schedule.pause", { id: 1 }],
      ]);
    }
  });

  it("goes to the window with its time, unless that is over", async () => {
    const { resume } = await import("$features/compose");
    edit(mail(1));
    edit({ ...mail(1), send_at: 1000 });
    expect(vi.mocked(resume).mock.calls).toEqual([
      [1, SOON + 1],
      [1, null],
    ]);
  });
});
