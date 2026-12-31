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

it("gives the focus back to where a menu came from after the sheet that it opened", () => {
  document.body.innerHTML =
    '<button id="mailbox"></button><div id="menu" data-open="false"><button id="edit"></button></div><input id="name" />';
  const at = (id: string) => document.getElementById(id)!;
  at("mailbox").focus();
  const closeMenu = layers.push(() => {});
  at("edit").focus();
  at("menu").setAttribute("inert", "");
  const closeSheet = layers.push(() => {});
  closeMenu();
  at("name").focus();
  closeSheet();
  expect(document.activeElement).toBe(at("mailbox"));
  expect(layers.count).toBe(0);
});
