import { tick } from "svelte";
import { beforeEach, expect, it, vi } from "vitest";
import type { MailRow } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { prefs } from "$lib/state/prefs.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const api = vi.hoisted(() => ({ snoozeMail: vi.fn(), listMail: vi.fn() }));
vi.mock("$features/inbox/api", async (all) => ({ ...(await all<object>()), ...api }));
const { box } = await import("$features/inbox/box.svelte");
const { when } = await import("$features/schedule");
const { next } = await import("./next.svelte");
const { snooze } = await import("./index");

const HOUR = 3_600_000;
const [action] = snooze.mailActions!;
const mail = (id: number, more: Partial<MailRow> = {}) =>
  ({ id, account: "studio", folder: "inbox", from: { name: "Ana", address: "ana@x.example" }, date: id, ...more }) as MailRow;

beforeEach(() => {
  api.snoozeMail.mockReset().mockResolvedValue(undefined);
  place.go("inbox");
  box.rows = [];
  notices.toastOpen = false;
});

it("is only for received mail that nobody has thrown away", () => {
  const fits = (more: Partial<MailRow>) => action!.fits(mail(1, more));
  expect([fits({}), fits({ folder: "archive" }), fits({ snoozed: 1 })]).toEqual([true, true, true]);
  for (const folder of ["sent", "drafts", "bin", "spam"] as const) expect(fits({ folder })).toBe(false);
  expect(fits({ folder: "archive", outgoing: true })).toBe(false);
});

it("says that mail waits longer only when all of it waits already", () => {
  const waiting = mail(1, { snoozed: 1 });
  expect([[], [mail(2)], [waiting, mail(2)], [waiting]].map((some) => action!.name(some))).toEqual([
    "Snooze",
    "Snooze",
    "Snooze",
    "Snooze longer",
  ]);
});

it("asks for the time, beginning with the one that all of the mails have", () => {
  const until = Date.now() + 50 * HOUR;
  const known = (...some: MailRow[]) => {
    action!.act(some, null);
    const { mode, at } = when.question!;
    when.close();
    return [mode, at];
  };
  expect(known(mail(1))).toEqual(["snooze", null]);
  expect(known(mail(1, { snoozed: until }), mail(2, { snoozed: until }))).toEqual(["snooze", until]);
  expect(known(mail(1, { snoozed: until }), mail(2))).toEqual(["snooze", null]);
});

it("snoozes until the time that was chosen, and says when the mail is back", async () => {
  const at = new Date();
  at.setDate(at.getDate() + 1);
  const until = at.setHours(8, 0, 0, 0);
  // One of them has this time already.
  action!.act([mail(1), mail(2), mail(3, { snoozed: until })], null);
  when.choose(until);
  await tick();
  await vi.waitFor(() => expect(notices.toastOpen).toBe(true));
  expect(notices.toast?.text.replace(/\s/gu, " ")).toBe("Back tomorrow, 8:00 AM");
  expect(api.snoozeMail.mock.calls).toEqual([[[1, 2], until]]);
  notices.undo();
  await vi.waitFor(() => expect(api.snoozeMail).toHaveBeenLastCalledWith([1, 2], undefined));
});

it("says below the title what comes back next, and in Compact only how many wait", async () => {
  const { status } = snooze.folders![0]!;
  const total = vi.spyOn(mailboxes, "total").mockReturnValue(0);
  expect(status!(null)).toBe("Nothing is snoozed");
  total.mockReturnValue(3);
  const at = { studio: new Date().setHours(23, 58, 0, 0), home: new Date().setHours(23, 59, 0, 0) };
  api.listMail.mockImplementation(({ account }: { account: "studio" | "home" }) =>
    Promise.resolve({ mails: [mail(1, { account, snoozed: at[account] })] }),
  );
  await next.look(["studio", "home"]);
  const said = (account: string | null) => status!(account)!.replace(/\s/gu, " ");
  expect([null, "home", "other"].map(said)).toEqual(["Next returns today, 11:58 PM", "Next returns today, 11:59 PM", "3 waiting"]);
  prefs.density = "compact";
  expect(said(null)).toBe("3 waiting");
  prefs.density = "spacious";
  total.mockRestore();
});
