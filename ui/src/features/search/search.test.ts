import { describe, expect, it } from "vitest";
import type { MailRow } from "$lib/api";
import { byFolder, remembered, terms } from "./search.svelte";

const row = (id: number, folder: MailRow["folder"]): MailRow => ({
  id,
  account: "home",
  folder,
  from: { name: "Bea", address: "bea@x.example" },
  to: [],
  outgoing: false,
  subject: "",
  snippet: "",
  date: 1000 - id,
  unread: false,
  starred: false,
  answered: false,
  has_files: false,
});

describe("search", () => {
  it("takes each word once, without quotes", () => {
    expect(terms('  Trip "Kyoto" trip  ')).toEqual(["Trip", "Kyoto"]);
    expect(terms("   ")).toEqual([]);
  });

  it("groups results by folder, in the order of the folders", () => {
    const groups = byFolder([row(1, "archive"), row(2, "inbox"), row(3, "archive"), row(4, "spam")]);
    expect(groups.map((group) => group.rows.map((mail) => mail.id))).toEqual([[2], [1, 3], [4]]);
    // What is snoozed is missing in its folder, so it is not among the mail of that one here either.
    const waiting = byFolder([row(1, "archive"), { ...row(2, "inbox"), snoozed: 5000 }, row(3, "inbox")]);
    expect(waiting.map((group) => [group.label, group.rows.map((mail) => mail.id)])).toEqual([
      ["Inbox", [3]],
      ["Snoozed", [2]],
      ["Archive", [1]],
    ]);
  });

  it("remembers the newest search first, each once, and only a few", () => {
    expect(remembered(["Kyoto", "bill"], "Bill")).toEqual(["Bill", "Kyoto"]);
    expect(remembered(["a"], "")).toEqual(["a"]);
    const many = Array.from({ length: 12 }, (_, index) => String(index));
    expect(remembered(many, "new")).toHaveLength(8);
  });
});
