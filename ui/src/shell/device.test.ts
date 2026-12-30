import { beforeEach, expect, it, vi } from "vitest";
import { layers } from "$lib/state/layers.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";
import { back } from "./device.svelte";

beforeEach(() => {
  screen.width = 400;
  place.go("inbox");
});

it("closes what lies on top before anything else", () => {
  place.page = "mailboxes";
  const close = vi.fn();
  const gone = layers.push(close);
  back()?.();
  expect(close).toHaveBeenCalledOnce();
  expect(place.page).toBe("mailboxes");
  gone();
});

it("goes home from other pages and folders, and then lets Android take over", () => {
  place.page = "mailboxes";
  back()?.();
  expect(place.page).toBe("mail");
  place.go("starred");
  back()?.();
  expect(place.folder).toBe("inbox");
  expect(back()).toBeNull();
});

it("ignores the page of the phone on a wide screen, where nobody sees it", () => {
  place.page = "mailboxes";
  screen.width = 1000;
  expect(back()).toBeNull();
});
