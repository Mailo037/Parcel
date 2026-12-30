import { describe, expect, it } from "vitest";
import type { MailRow } from "$lib/api";
import { initials, splitAddress } from "$lib/text";
import { grouped, rowName } from "./rows";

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
    const groups = grouped([row(now + 48 * hour), row(now), row(now - 24 * hour), row(now - 72 * hour), row(now - 900 * hour)], now);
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

describe("names", () => {
  it("makes initials", () => {
    expect(["Kiln & Co.", "tomas@x.example", "", "Ängström", "張 偉"].map(initials)).toEqual(["KC", "T", "?", "Ä", "張偉"]);
  });
  it("splits an address behind the last @", () => expect(splitAddress("a@b@c.example")).toEqual(["a@b@", "c.example"]));
});
