import { afterEach, expect, it } from "vitest";
import { layers } from "./layers.svelte";

const later = () => new Promise((done) => setTimeout(done));
const byId = (id: string) => document.getElementById(id)!;

afterEach(() => (document.body.innerHTML = ""));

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

it("keeps pages in the order they opened", () => {
  const closed: string[] = [];
  const search = layers.push(() => closed.push("search"), undefined, true);
  const sheet = layers.push(() => closed.push("sheet"));
  const mail = layers.push(() => closed.push("mail"), undefined, true);
  layers.closeTop();
  sheet();
  layers.closeTop();
  mail();
  layers.closeTop();
  search();
  expect(closed).toEqual(["sheet", "mail", "search"]);
});

it("gives the keyboard back to where it was, but never to something behind another layer", async () => {
  document.body.innerHTML = `
    <button id="write"></button>
    <div role="dialog" id="mail"><button id="close"></button><input id="to" data-autofocus /></div>
    <div role="alertdialog" id="question"><button id="keep"></button></div>`;
  byId("write").focus();
  // Both open at the same moment, so the keyboard is still outside.
  const closeMail = layers.push(() => {}, byId("mail"));
  const closeQuestion = layers.push(() => {}, byId("question"));
  await later();
  expect(document.activeElement?.id).toBe("keep");
  closeQuestion();
  expect(document.activeElement?.id).toBe("to");

  byId("close").focus();
  const again = layers.push(() => {}, byId("question"));
  await later();
  again();
  expect(document.activeElement?.id).toBe("close");
  closeMail();
  expect(document.activeElement?.id).toBe("write");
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
