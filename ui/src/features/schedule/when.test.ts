import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Picker } from "./picker.svelte";
import { when } from "./when.svelte";

const now = new Date(2027, 0, 12, 9, 40);
const at = (day: number, hour: number, minute = 0) => new Date(2027, 0, day, hour, minute).getTime();
const plain = (text: string) => text.replace(/\s/gu, " ");
const answer = vi.fn();

beforeEach(() => {
  vi.useFakeTimers({ now });
  answer.mockClear();
});
afterEach(() => vi.useRealTimers());

describe("picking a time", () => {
  it("starts with the known time, or with tomorrow morning", () => {
    expect(new Picker({ mode: "move", at: at(14, 18), answer }).at).toBe(at(14, 18));
    const fresh = new Picker({ mode: "send", at: null, answer });
    expect([fresh.at, fresh.now, plain(fresh.text)]).toEqual([at(13, 8), true, "8:00 AM"]);
    expect(new Picker({ mode: "move", at: at(11, 8), answer }).at).toBe(at(13, 8));
  });

  it("has no right away for mail that comes back later", () => {
    const picker = new Picker({ mode: "snooze", at: null, answer });
    expect([picker.at, picker.now]).toEqual([at(13, 8), false]);
    expect(picker.quick.map(({ id }) => id)).toEqual(["afternoon", "evening", "tomorrow", "monday"]);
  });

  it("keeps the time when the day changes, and never goes into the past", () => {
    const picker = new Picker({ mode: "move", at: at(14, 18, 30), answer });
    picker.pickDay(new Date(2027, 1, 3));
    expect(picker.at).toBe(new Date(2027, 1, 3, 18, 30).getTime());
    expect(picker.month.getMonth()).toBe(1);
    picker.pickDay(new Date(2027, 0, 4));
    expect(picker.at).toBe(at(12, 18, 30));
  });

  it("follows what is typed and tidies it up afterwards", () => {
    const picker = new Picker({ mode: "move", at: at(14, 18), answer });
    picker.type("1430");
    expect([picker.at, picker.text]).toEqual([at(14, 14, 30), "1430"]);
    picker.type("14:3x");
    picker.tidy();
    expect([picker.at, plain(picker.text)]).toEqual([at(14, 14, 30), "2:30 PM"]);
  });

  it("goes by half hours into the next day, but not into yesterday", () => {
    const picker = new Picker({ mode: "move", at: at(12, 23, 45), answer });
    picker.shift(1);
    expect(picker.at).toBe(at(13, 0, 15));
    picker.shift(-1);
    expect(picker.at).toBe(at(12, 23, 45));
    picker.pick(at(12, 0, 15));
    picker.shift(-1);
    expect(picker.at).toBe(at(12, 0, 15));
  });

  it("does not open the months before this one", () => {
    const picker = new Picker({ mode: "send", at: null, answer });
    picker.turn(-1);
    expect(picker.month.getMonth()).toBe(0);
    picker.turn(1);
    expect([picker.month.getMonth(), picker.firstMonth]).toEqual([1, false]);
  });
});

describe("the question", () => {
  it("closes with the answer", () => {
    when.ask(null, { mode: "send", at: at(14, 18), remind: true, answer });
    when.choose(null);
    expect(when.open).toBe(false);
    expect(answer).toHaveBeenCalledWith(null, true);
  });

  it("stays open for a time that is over", () => {
    when.ask(null, { mode: "send", at: null, answer });
    when.choose(now.getTime());
    expect([when.open, when.picker!.late]).toEqual([true, true]);
    expect(answer).not.toHaveBeenCalled();
    when.picker!.shift(1);
    expect(when.picker!.late).toBe(false);
    when.close();
  });
});
