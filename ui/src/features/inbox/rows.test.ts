import { describe, expect, it } from "vitest";
import type { MailRow } from "$lib/api";
import { initials, splitAddress } from "$lib/text";
import { grouped, inInbox, inOrder, rowLabel, rowName, rowTime } from "./rows";

const now = new Date(2026, 11, 30, 12).getTime();
const row = (date: number, extra: Partial<MailRow> = {}): MailRow => ({
  id: date,
  account: "a",
  folder: "inbox",
  from: { name: "Jonas", address: "j@x.example" },
  to: [],
  outgoing: false,
  subject: "",
  snippet: "",
  date,
  unread: false,
  starred: false,
  answered: false,
  has_files: false,
  ...extra,
});

describe("the list", () => {
  it("groups by day and keeps a mail from the future with today", () => {
    const hour = 3_600_000;
    const rows = [row(now + 48 * hour), row(now), row(now - 24 * hour), row(now - 72 * hour), row(now - 900 * hour)];
    const groups = grouped(rows, "inbox", now);
    expect(groups.map((group) => [group.label, group.rows.length])).toEqual([
      ["Today", 2],
      ["Yesterday", 1],
      ["Earlier", 2],
    ]);
  });

  it("shows the sender, or the recipients of own mail", () => {
    expect(rowName(row(now))).toBe("Jonas");
    expect(rowName(row(now, { outgoing: true, to: [{ name: "", address: "ana@x.example" }] }))).toBe("To ana@x.example");
    expect(rowName(row(now, { outgoing: true }))).toBe("No recipient");
  });
});

describe("mail that comes back later", () => {
  const hour = 3_600_000;
  const plain = (text: string) => text.replace(/\s/gu, " ");
  const old = now - 900 * hour;

  it("stands under the day when it comes back, the next one first", () => {
    const late = row(old, { id: 1, snoozed: now - 1000 });
    const rows = [row(old, { id: 2, snoozed: now + 24 * hour }), row(old, { id: 3, snoozed: now + 72 * hour }), late];
    rows.push(row(old, { id: 4, snoozed: now + 5 * hour }), row(old, { id: 5, snoozed: now + 900 * hour }));
    const groups = grouped(rows.sort(inOrder("snoozed")), "snoozed", now);
    expect(groups.map((group) => [group.label, group.rows.map(({ id }) => id)])).toEqual([
      ["Today", [1, 4]],
      ["Tomorrow", [2]],
      ["Jan 2, 2027", [3]],
      ["Feb 6, 2027", [5]],
    ]);
    expect(plain(rowTime(rows.at(-1)!, "snoozed", now))).toBe("12:00 AM");
  });

  it("stands in the inbox at the time when it came back, and nowhere else", () => {
    const back = row(old, { id: 1, back: now - 2 * hour });
    const rows = [back, row(now - hour), row(now - 24 * hour)];
    const label = (view: "inbox" | "starred") =>
      grouped([...rows].sort(inOrder(view)), view, now).map((group) => [group.label, group.rows.length]);
    expect(label("inbox")).toEqual([
      ["Today", 2],
      ["Yesterday", 1],
    ]);
    expect(label("starred")).toEqual([
      ["Today", 1],
      ["Yesterday", 1],
      ["Earlier", 1],
    ]);
    expect(plain(rowTime(back, "inbox", now))).toBe("10:00 AM");
    expect(plain(rowLabel(back, "inbox", now))).toBe("Jonas, No subject, 10:00 AM, Came back");
    expect(plain(rowLabel(back, "starred", now))).toBe("Jonas, No subject, Mon, Nov 23");
  });

  it("is not in the inbox while it waits", () => {
    expect([row(now), row(now, { snoozed: now + hour }), row(now, { folder: "archive" })].map(inInbox)).toEqual([true, false, false]);
  });
});

describe("names", () => {
  it("makes initials", () => {
    expect(["Kiln & Co.", "tomas@x.example", "", "Ängström", "張 偉"].map(initials)).toEqual(["KC", "T", "?", "Ä", "張偉"]);
  });
  it("splits an address behind the last @", () => expect(splitAddress("a@b@c.example")).toEqual(["a@b@", "c.example"]));
});
