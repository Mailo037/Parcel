import { describe, expect, it } from "vitest";
import { languages } from "$lib/i18n";
import { parseTime, quickChoices, whenInText, whenLabel, whenShort } from "./times";

// A place where the clocks change, on every computer that runs the tests.
process.env.TZ = "Europe/Berlin";

const at = (...parts: [number, number, number, number, number?]) => new Date(...parts).getTime();
/** The language writes narrow spaces before AM and PM. */
const plain = (text: string) => text.replace(/\s/gu, " ");

describe("suggestions", () => {
  const ids = (now: number) => quickChoices(now).map((choice) => choice.id);
  const of = (now: number, id: string) => quickChoices(now).find((choice) => choice.id === id)?.at;

  it("offers an hour, the afternoon, tomorrow and Monday", () => {
    const now = at(2027, 0, 12, 9, 41);
    expect(quickChoices(now)).toEqual([
      { id: "hour", at: at(2027, 0, 12, 10, 45) },
      { id: "afternoon", at: at(2027, 0, 12, 14) },
      { id: "tomorrow", at: at(2027, 0, 13, 8) },
      { id: "monday", at: at(2027, 0, 18, 8) },
    ]);
  });

  it("goes from the afternoon to the evening, and then leaves both out", () => {
    expect(ids(at(2027, 0, 12, 13, 30))).toContain("afternoon");
    expect(ids(at(2027, 0, 12, 13, 31))).toEqual(["hour", "evening", "tomorrow", "monday"]);
    expect(ids(at(2027, 0, 12, 17, 30))).toContain("evening");
    expect(ids(at(2027, 0, 12, 17, 31))).toEqual(["hour", "tomorrow", "monday"]);
  });

  it("offers the afternoon and the evening for mail that comes back, and no hour", () => {
    const now = at(2027, 0, 12, 9, 41);
    expect(quickChoices(now, true)).toEqual([
      { id: "afternoon", at: at(2027, 0, 12, 14) },
      { id: "evening", at: at(2027, 0, 12, 18) },
      { id: "tomorrow", at: at(2027, 0, 13, 8) },
      { id: "monday", at: at(2027, 0, 18, 8) },
    ]);
    const later = (hour: number) => quickChoices(at(2027, 0, 12, hour), true).map((choice) => choice.id);
    expect(later(14)).toEqual(["evening", "tomorrow", "monday"]);
    expect(later(18)).toEqual(["tomorrow", "monday"]);
  });

  it("offers Monday only when it is not tomorrow", () => {
    expect(ids(at(2027, 0, 17, 9))).not.toContain("monday");
    expect(of(at(2027, 0, 16, 9), "monday")).toBe(at(2027, 0, 18, 8));
    expect(of(at(2027, 0, 18, 6), "monday")).toBe(at(2027, 0, 25, 8));
  });

  it("keeps a full five minutes and crosses midnight", () => {
    expect(of(at(2027, 0, 12, 9, 40), "hour")).toBe(at(2027, 0, 12, 10, 40));
    expect(of(at(2027, 0, 31, 23, 30), "hour")).toBe(at(2027, 1, 1, 0, 30));
    expect(of(at(2027, 0, 31, 23, 30), "tomorrow")).toBe(at(2027, 1, 1, 8));
  });

  it("stays at eight o'clock over a clock change", () => {
    for (const now of [at(2027, 2, 27, 12), at(2027, 9, 30, 12)]) expect(new Date(of(now, "tomorrow")!).getHours()).toBe(8);
    // The hour that does not exist in spring is skipped: an hour after 01:30 is 03:30.
    expect(of(at(2027, 2, 28, 1, 30), "hour")).toBe(at(2027, 2, 28, 3, 30));
  });
});

describe("typed times", () => {
  it.each([
    ["14:30", 14, 30],
    ["1430", 14, 30],
    ["14.30", 14, 30],
    ["14 h 30", 14, 30],
    ["930", 9, 30],
    ["9", 9, 0],
    [" 08:05 ", 8, 5],
    ["0:15", 0, 15],
    ["2:30 pm", 14, 30],
    ["2:30\u202fPM", 14, 30],
    ["2 p.m.", 14, 0],
    ["230p", 14, 30],
    ["12 am", 0, 0],
    ["12:05 pm", 12, 5],
    ["14:30 pm", 14, 30],
  ])("%s", (typed, hour, minute) => expect(parseTime(typed, "en")).toEqual({ hour, minute }));

  it.each([
    ["zh", "下午2点30分", 14, 30],
    ["zh", "2点", 2, 0],
    ["ja", "午後2時30分", 14, 30],
    ["ko", "오후 2시 30분", 14, 30],
    ["de", "8 Uhr", 8, 0],
    ["de", "8 Uhr abends", 20, 0],
    ["fr", "2h30", 2, 30],
    ["fr", "9 h", 9, 0],
    ["en", "8 in the evening", 20, 0],
    ["en", "8 at night", 20, 0],
    ["en", "2 at night", 2, 0],
    ["en", "at 8 pm", 20, 0],
    ["es", "a las 8 de la tarde", 20, 0],
    ["ru", "8 вечера", 20, 0],
    ["ru", "8 ч", 8, 0],
    ["zh", "晚上8点", 20, 0],
    ["pl", "9 godz.", 9, 0],
    ["da", "kl. 9", 9, 0],
    ["de", "um 14 Uhr 30", 14, 30],
    ["de", "20 Uhr abends", 20, 0],
    ["en", "8 o'clock", 8, 0],
    ["es", "a 12:30", 12, 30],
    ["it", "alle ore 8", 8, 0],
    ["pl", "o godz. 8", 8, 0],
    ["ru", "в 8 вечера", 20, 0],
    ["tr", "saat 9", 9, 0],
    ["ja", "20時30分", 20, 30],
    ["ja", "午後0時30分", 12, 30],
    ["ja", "午前0:30", 0, 30],
    ["en", "0:30 pm", 12, 30],
  ])("in %s: %s", (code, typed, hour, minute) => expect(parseTime(typed, code)).toEqual({ hour, minute }));

  it.each([
    ["en", ["8 dinner", "20 dinner", "half past 8", "ten to 8", "5 to 12", "eve 8", "9-12", "9/12", "8 and a half"]],
    ["de", ["halb 8", "um halb 8", "halb 8 abends", "5 vor 12", "viertel 8", "kurz vor 8"]],
    ["nl", ["half 8", "kwart voor 8"]],
    ["sv", ["halv 8"]],
    ["cs", ["půl 8"]],
    ["hu", ["fél 8", "negyed 8"]],
    ["pl", ["wpół do 8", "za 8"]],
    ["ru", ["пол 8", "без 8"]],
    ["fr", ["ce soir 8h", "20h et demie", "8 moins 10"]],
    ["it", ["sera 8", "20 e mezza"]],
    ["fi", ["puoli 8", "ilta 8"]],
    ["es", ["20 y media"]],
    ["tr", ["20 buçuk"]],
    ["ja", ["20時半", "8時半"]],
    ["zh", ["20点半", "差5分8点"]],
    ["ko", ["20시 반"]],
  ])("in %s: never guesses what %j means", (code, typed) => expect(typed.filter((one) => parseTime(one, code) !== null)).toEqual([]));

  it.each(["", "abc", "25:00", "24:00", "14:60", "14:3", "12345", "7:30:00"])("%s is none", (typed) =>
    expect(parseTime(typed, "en")).toBeNull(),
  );

  it.each([...languages.map(({ code }) => code), "ar-EG", "bn", "es-MX", "fr-CA"])("reads its own way of writing in %s", (code) => {
    const written = [undefined, true, false].map((hour12) => new Intl.DateTimeFormat(code, { hour: "numeric", minute: "2-digit", hour12 }));
    for (const format of [...written, new Intl.DateTimeFormat(code, { timeStyle: "short" })])
      for (let hour = 0; hour < 24; hour += 1)
        expect([hour, parseTime(format.format(new Date(2027, 0, 1, hour, 5)), code)]).toEqual([hour, { hour, minute: 5 }]);
  });
});

describe("names of times", () => {
  const now = at(2027, 0, 12, 23, 59);
  it.each([
    [at(2027, 0, 12, 0), "Today, 12:00 AM", "today, 12:00 AM"],
    [at(2027, 0, 13, 0), "Tomorrow, 12:00 AM", "tomorrow, 12:00 AM"],
    [at(2027, 0, 11, 23, 59), "Yesterday, 11:59 PM", "yesterday, 11:59 PM"],
    [at(2027, 0, 14, 8), "Thursday, 8:00 AM", "Thursday, 8:00 AM"],
    [at(2027, 0, 18, 8), "Monday, 8:00 AM", "Monday, 8:00 AM"],
    [at(2027, 0, 19, 8), "Tue, Jan 19, 8:00 AM", "Tue, Jan 19, 8:00 AM"],
    [at(2027, 0, 10, 8), "Sun, Jan 10, 8:00 AM", "Sun, Jan 10, 8:00 AM"],
    [at(2028, 0, 1, 8), "Jan 1, 2028, 8:00 AM", "Jan 1, 2028, 8:00 AM"],
  ])("%#", (when, label, inText) => {
    expect(plain(whenLabel(when, now))).toBe(label);
    expect(plain(whenInText(when, now))).toBe(inText);
  });

  it("counts days over a clock change and over the end of a year", () => {
    expect(whenLabel(at(2027, 2, 28, 23), at(2027, 2, 27, 1))).toMatch(/^Tomorrow/);
    expect(whenLabel(at(2027, 9, 31, 0), at(2027, 9, 30, 23))).toMatch(/^Tomorrow/);
    expect(whenLabel(at(2027, 0, 1, 0), at(2026, 11, 31, 23))).toMatch(/^Tomorrow/);
  });

  it("is short beside a suggestion", () => {
    const morning = at(2027, 0, 12, 9);
    expect(plain(whenShort(at(2027, 0, 12, 14), morning))).toBe("2:00 PM");
    expect(plain(whenShort(at(2027, 0, 13, 8), morning))).toBe("Wed 8:00 AM");
    expect(plain(whenShort(at(2027, 0, 19, 8), morning))).toBe("Jan 19 8:00 AM");
  });
});
