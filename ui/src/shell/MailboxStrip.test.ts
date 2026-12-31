import { flushSync, mount, unmount } from "svelte";
import { afterEach, expect, it, vi } from "vitest";
import type { Account } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
  window.ResizeObserver ??= class {
    observe() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver;
});
// The features load as a whole first, as in the app.
await import("$features");
const { default: MailboxStrip } = await import("./MailboxStrip.svelte");

const box = (id: string): Account => ({
  id,
  name: id,
  address: `${id}@x.example`,
  sender_name: "",
  provider: "other",
  stamp: "letter",
  color: "teal",
  state: { kind: "ready" },
  unread: 0,
});

let gone: (() => unknown) | undefined;
afterEach(() => {
  gone?.();
  mailboxes.all = [];
});

const show = (accounts: Account[]) => {
  mailboxes.all = accounts;
  const strip = mount(MailboxStrip, { target: document.body });
  gone = () => unmount(strip);
  flushSync();
};

it("has nothing to choose with one mailbox", () => {
  show([box("timo")]);
  expect(document.querySelector(".strip")).toBeNull();
});

it("offers all mailboxes and each one with two", () => {
  show([box("timo"), box("work")]);
  expect(document.querySelectorAll(".strip button")).toHaveLength(3);
  expect(document.querySelector(".strip .stamp.letters text")?.textContent).toBe("T");
});
