import { beforeEach, expect, it, vi } from "vitest";
import type { MailRow } from "$lib/api";
import { place } from "$lib/state/place.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { swipeAction } = await import("./swipes");

const mail = (more: Partial<MailRow> = {}) => ({ id: 1, folder: "inbox", unread: true, starred: false, ...more }) as MailRow;

beforeEach(() => place.go("inbox"));

it("offers what makes sense for the mail", () => {
  expect(swipeAction(mail(), "archive")).toMatchObject({ text: "Archive", leaves: true });
  expect(swipeAction(mail({ folder: "archive" }), "archive")).toMatchObject({ text: "Move to inbox", icon: "inbox" });
  expect(swipeAction(mail({ folder: "drafts" }), "archive")).toBeUndefined();
  expect(swipeAction(mail({ folder: "sent" }), "archive")).toBeUndefined();
  expect(swipeAction(mail({ folder: "bin" }), "archive")).toMatchObject({ text: "Move to inbox" });
  expect(swipeAction(mail({ folder: "bin", outgoing: true }), "archive")).toBeUndefined();
  expect(swipeAction(mail(), "read")).toMatchObject({ text: "Mark as read" });
  expect(swipeAction(mail({ unread: false, starred: true }), "star")).toMatchObject({ text: "Remove star" });
  expect(swipeAction(mail(), "none")).toBeUndefined();
});

it("keeps the row where it is when a question comes first or the mail stays in the list", () => {
  expect(swipeAction(mail(), "delete")).toMatchObject({ tone: "danger", leaves: true });
  expect(swipeAction(mail({ folder: "bin" }), "delete")).toMatchObject({ leaves: false });
  expect(swipeAction(mail({ starred: true }), "star")).toMatchObject({ leaves: false });
  place.go("starred");
  expect(swipeAction(mail({ starred: true }), "star")).toMatchObject({ leaves: true });
  expect(swipeAction(mail({ starred: true }), "archive")).toMatchObject({ leaves: false });
  expect(swipeAction(mail({ starred: true }), "delete")).toMatchObject({ leaves: true });
});
