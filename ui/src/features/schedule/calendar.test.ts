import { describe, expect, it } from "vitest";
import { addDays, addMonths, dayAfterKey, monthWeeks, weekdays, weekStart } from "./calendar";

// A place where the clocks change, on every computer that runs the tests.
process.env.TZ = "Europe/Berlin";

const day = (year: number, month: number, date: number) => new Date(year, month - 1, date);
const written = (date: Date | null) => date && [date.getFullYear(), date.getMonth() + 1, date.getDate()].join("-");

describe("the week", () => {
  it("starts where the language starts it", () => {
    expect([weekStart("en"), weekStart("de"), weekStart("ar")]).toEqual([7, 1, 6]);
  });

  it("names its days from the first one on", () => {
    expect(weekdays(1).map((name) => name.short)).toEqual(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]);
    expect(weekdays(7)[0]).toEqual({ short: "Sun", long: "Sunday" });
  });
});

describe("a month", () => {
  it.each([
    [2027, 1, 1, "2026-12-28", "2027-2-7"],
    [2027, 1, 7, "2026-12-27", "2027-2-6"],
    [2027, 1, 6, "2026-12-26", "2027-2-5"],
    [2027, 2, 1, "2027-2-1", "2027-3-14"],
  ])("%i-%i with the week from %i", (year, month, first, from, to) => {
    const days = monthWeeks(day(year, month, 1), first).flat();
    expect([days.length, written(days[0]!), written(days.at(-1)!)]).toEqual([42, from, to]);
  });

  it("has every day once, also when the clocks change", () => {
    for (const month of [3, 10]) {
      const days = monthWeeks(day(2027, month, 1), 1)
        .flat()
        .map(written);
      expect(new Set(days).size).toBe(42);
    }
    expect(written(addDays(day(2027, 10, 31), 1))).toBe("2027-11-1");
  });

  it("ends earlier than another one", () => {
    expect(written(addMonths(day(2027, 1, 31), 1))).toBe("2027-2-28");
    expect(written(addMonths(day(2028, 1, 31), 1))).toBe("2028-2-29");
    expect(written(addMonths(day(2027, 1, 31), -2))).toBe("2026-11-30");
  });
});

describe("keys", () => {
  it.each([
    ["ArrowRight", false, "2027-1-14"],
    ["ArrowRight", true, "2027-1-12"],
    ["ArrowLeft", false, "2027-1-12"],
    ["ArrowUp", false, "2027-1-6"],
    ["ArrowDown", false, "2027-1-20"],
    ["Home", false, "2027-1-11"],
    ["End", false, "2027-1-17"],
    ["PageUp", false, "2026-12-13"],
    ["PageDown", false, "2027-2-13"],
    ["a", false, null],
  ])("%s, right to left: %s", (key, rtl, to) => expect(written(dayAfterKey(day(2027, 1, 13), key, rtl, 1))).toBe(to));

  it("finds the ends of a week that starts on Sunday", () => {
    expect(written(dayAfterKey(day(2027, 1, 13), "Home", false, 7))).toBe("2027-1-10");
    expect(written(dayAfterKey(day(2027, 1, 13), "End", false, 7))).toBe("2027-1-16");
  });
});
