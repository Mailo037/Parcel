import { describe, expect, it } from "vitest";
import type { Planned, PlannedState, Unanswered } from "$lib/api";
import { addressed, grouped, names, rowLabel, rowNote, rowTime } from "./groups";

const now = new Date(2027, 0, 12, 12).getTime();
const HOUR = 3_600_000;
const mail = (id: number, send_at: number, state: PlannedState = { kind: "waiting" }): Planned => ({
  id,
  account: "a",
  to: [{ name: "Ana", address: "ana@x.example" }],
  subject: `Mail ${id}`,
  snippet: "First words",
  has_files: false,
  send_at,
  state,
});
const unanswered: Unanswered = {
  id: 1,
  account: "a",
  to: [],
  subject: "",
  message_id: "<1@x.example>",
  sent_at: now - 96 * HOUR,
  due_at: now - 24 * HOUR,
};
const plain = (text: string) => text.replace(/\s/gu, " ");

describe("the folder", () => {
  it("puts trouble first, then what nobody answered, then the days", () => {
    const planned = [
      mail(1, now - HOUR, { kind: "failed", code: "recipient_refused", refused: [] }),
      mail(2, now + HOUR, { kind: "retrying", code: "offline", next: now + 2 * HOUR }),
      mail(3, now + 2 * HOUR),
      mail(4, now + 3 * HOUR, { kind: "paused" }),
      mail(5, now + 24 * HOUR),
      mail(6, now + 24 * 6 * HOUR),
    ];
    expect(
      grouped({ planned, unanswered: [unanswered] }, now).map((group) => [group.label, group.entries.map((entry) => entry.key)]),
    ).toEqual([
      ["Needs you", ["planned-1", "planned-4"]],
      ["No reply yet", ["unanswered-1"]],
      ["Today", ["planned-2", "planned-3"]],
      ["Tomorrow", ["planned-5"]],
      ["Mon, Jan 18", ["planned-6"]],
    ]);
    expect(grouped({ planned: [], unanswered: [] }, now)).toEqual([]);
  });

  it("changes the day at midnight", () => {
    const planned = [mail(1, new Date(2027, 0, 12, 23, 59).getTime()), mail(2, new Date(2027, 0, 13, 0).getTime())];
    expect(grouped({ planned, unanswered: [] }, now).map((group) => group.label)).toEqual(["Today", "Tomorrow"]);
  });

  it("says in the row what is going on", () => {
    const row = (state?: PlannedState) => ({ kind: "planned", key: "planned-1", mail: mail(1, now + 26 * HOUR, state) }) as const;
    const failed = row({ kind: "failed", code: "send_refused", refused: [] });
    expect(rowNote(row(), now)).toBe("First words");
    expect(rowNote(failed, now)).toBe("Your provider refused this mail");
    expect(plain(rowNote(row({ kind: "retrying", code: "offline", next: now }), now))).toBe("Next try today, 12:00 PM");
    expect(plain(rowLabel(row(), now))).toBe("To Ana, Mail 1, Leaves tomorrow, 2:00 PM");
    expect(rowLabel(failed, now)).toBe("To Ana, Mail 1, Your provider refused this mail");
    expect(plain(rowTime(row(), now))).toBe("2:00 PM");
    expect(rowTime(failed, now)).toBe("Tomorrow");
  });

  it("names people", () => {
    const people = [
      { name: "Ana", address: "ana@x.example" },
      { name: "", address: "b@x.example" },
    ];
    expect(names(people)).toBe("Ana, b@x.example");
    expect(names([])).toBe("No recipient");
    const five = ["a", "b", "c", "d", "e"].map((user) => ({ name: "", address: `${user}@x.example` }));
    const label = rowLabel({ kind: "planned", key: "planned-1", mail: { ...mail(1, now), to: five } }, now);
    expect(label).toContain("To a@x.example, b@x.example, c@x.example and 2 more, Mail 1");
    expect(addressed(people)).toBe("Ana (ana@x.example), b@x.example");
  });
});
