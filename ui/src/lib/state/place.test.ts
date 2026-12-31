import { beforeEach, expect, it } from "vitest";
import { place } from "./place.svelte";

beforeEach(() => {
  place.order = {
    folders: () => ["inbox", "starred", "bin"],
    pages: () => ["boxes"],
    accounts: () => ["home", "work"],
  };
  place.go("inbox");
  place.only(null);
});

it("knows which way the last step went", () => {
  place.go("starred");
  expect(place.way).toBe(1);
  place.go("inbox");
  expect(place.way).toBe(-1);
  place.page = "boxes";
  expect(place.way).toBe(1);
  // From another page into another folder: what one sees is the page that goes.
  place.go("bin");
  expect(place.way).toBe(-1);
  place.only("work");
  expect(place.way).toBe(1);
  place.only("home");
  expect(place.way).toBe(-1);
  place.only(null);
  expect(place.way).toBe(-1);
  place.go("bin");
  expect(place.way).toBe(-1);
});

it("knows when nobody saw what was there before", () => {
  place.go("starred");
  expect(place.unseen).toBe(false);
  place.page = "boxes";
  place.go("inbox");
  expect(place.unseen).toBe(true);
  place.only("work");
  expect(place.unseen).toBe(false);
  // Tapping a mailbox on another page opens its inbox.
  place.page = "boxes";
  place.only("home");
  place.go("inbox");
  expect(place.unseen).toBe(true);
  // The same place again changes nothing.
  place.go("inbox");
  expect(place.unseen).toBe(true);
});
