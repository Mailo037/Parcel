import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { place } from "$lib/state/place.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { default: FolderSheet } = await import("./FolderSheet.svelte");

let gone: () => unknown;
const onclose = vi.fn();

beforeEach(() => {
  place.page = "mail";
  place.go("inbox");
  const app = mount(FolderSheet, { target: document.body, props: { open: true, onclose } });
  gone = () => unmount(app);
  flushSync();
});
afterEach(() => {
  gone();
  onclose.mockClear();
});

it("lets the list come from above or below, as the folders stand in the sheet", () => {
  const rows = [...document.querySelectorAll<HTMLButtonElement>(".pfold .mi")];
  rows[1]!.click();
  flushSync();
  expect(place.folder).not.toBe("inbox");
  expect([place.way, place.axis]).toEqual([1, "y"]);
  expect(onclose).toHaveBeenCalledOnce();
  rows[0]!.click();
  expect([place.way, place.axis]).toEqual([-1, "y"]);
});
