import { beforeEach, expect, it, vi } from "vitest";
import type { MailRow } from "$lib/api";
import { place } from "$lib/state/place.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { swipeAction, swipeChoice, swipeChoices } = await import("./swipes");
const { features } = await import("$features");

const mail = (more: Partial<MailRow> = {}) => ({ id: 1, folder: "inbox", unread: true, starred: false, ...more }) as MailRow;

beforeEach(() => place.go("inbox"));

it("offers what makes sense for the mail", () => {
  expect(swipeAction(mail(), "archive")).toMatchObject({ text: "Archive", leaves: true });
  expect(swipeAction(mail({ folder: "archive" }), "archive")).toMatchObject({ text: "Move to inbox", icon: "inbox" });
  expect(swipeAction(mail({ folder: "drafts" }), "archive")).toBeUndefined();
  expect(swipeAction(mail({ folder: "sent" }), "archive")).toBeUndefined();
  expect(swipeAction(mail({ folder: "bin" }), "archive")).toMatchObject({ text: "Move to inbox" });
  expect(swipeAction(mail({ folder: "bin", outgoing: true }), "archive")).toBeUndefined();
  // While it waits it only looks as if it were in the inbox.
  expect(swipeAction(mail({ snoozed: Date.now() + 1000 }), "archive")).toMatchObject({ text: "Move to inbox", icon: "inbox" });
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

it("offers what other features do with mail, and lets the row come back because that may ask first", () => {
  const act = vi.fn();
  const name = (mails: readonly MailRow[]) => (mails.length > 0 ? "Print this" : "Print");
  const print = { id: "print", icon: "send" as const, name, fits: (one: MailRow) => one.folder !== "bin", act };
  features.push({ id: "printer", mailActions: [print] });
  expect(swipeChoices().map(({ id }) => id)).toEqual(expect.arrayContaining(["archive", "delete", "read", "star", "print", "none"]));
  expect([swipeChoice("print").text, swipeChoices().at(-1)!.id]).toEqual(["Print", "none"]);
  const some = mail();
  const pull = swipeAction(some, "print")!;
  expect(pull).toMatchObject({ text: "Print this", icon: "send" });
  expect(pull.leaves).toBeFalsy();
  pull.act();
  expect(act).toHaveBeenCalledWith([some], null);
  expect(swipeAction(mail({ folder: "bin" }), "print")).toBeUndefined();
  features.pop();
  // The feature is gone, but the choice is still saved.
  expect(swipeAction(some, "print")).toBeUndefined();
  expect(swipeChoice("print").text).toBe("Nothing");
});
