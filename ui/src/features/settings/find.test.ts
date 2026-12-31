import { expect, test } from "vitest";
import type { SettingsPage } from "$lib/feature";
import { findSettings } from "./find";

const page = (id: string, finds: string[]): SettingsPage => ({
  id,
  name: id as never,
  icon: "gear",
  order: 0,
  finds: () => finds,
  Body: null as never,
});
const PAGES = [page("Aussehen", ["Design", "Hell", "Dunkel", "Ansicht"]), page("Postfächer", ["Postfach hinzufügen", "Arbeit"])];
const name = (entry: SettingsPage) => entry.id;
const shown = (words: string) => findSettings(PAGES, words, name).map(({ page, text }) => `${page.id}${text ? ` › ${text}` : ""}`);

test("finds things on the pages and the pages themselves, in their order", () => {
  expect(shown("post")).toEqual(["Postfächer", "Postfächer › Postfach hinzufügen"]);
  expect(shown("dunk")).toEqual(["Aussehen › Dunkel"]);
});

test("ignores accents and capitals and wants every word", () => {
  expect(shown("POSTFACHER")).toEqual(["Postfächer"]);
  expect(shown("postfach hinzu")).toEqual(["Postfächer › Postfach hinzufügen"]);
  expect(shown("hell blau")).toEqual([]);
});

test("an empty search finds nothing, and a thing named like its page is not shown twice", () => {
  expect(shown("  ")).toEqual([]);
  expect(findSettings([page("Sprache", ["sprache"])], "spr", name)).toHaveLength(1);
});
