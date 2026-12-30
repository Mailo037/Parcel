import { expect, it } from "vitest";
import { layers } from "./layers.svelte";

it("closes the topmost layer first", () => {
  const closed: string[] = [];
  const ends = ["page", "sheet"].map((name) => layers.push(() => closed.push(name)));
  layers.closeTop();
  ends.pop()!();
  layers.closeTop();
  ends.pop()!();
  expect(closed).toEqual(["sheet", "page"]);
  expect(layers.closeTop()).toBe(false);
});

it("keeps a page below its sheets when it is drawn anew", () => {
  const closed: string[] = [];
  const page = () => layers.push(() => closed.push("page"), undefined, true);
  const old = page();
  const sheet = layers.push(() => closed.push("sheet"));
  old();
  const next = page();
  layers.closeTop();
  expect(closed).toEqual(["sheet"]);
  sheet();
  next();
  expect(layers.count).toBe(0);
});
