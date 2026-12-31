import { expect, it } from "vitest";
import { layers } from "./layers.svelte";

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
