import { afterEach, expect, it, vi } from "vitest";
import { use, type Bridge } from "$lib/api";
import { notices } from "$lib/state/notices.svelte";
import { copy, toClipboard } from "./copy";

use({ platform: "web" } as Bridge);
const browser = (writeText: () => Promise<void>, byHand: boolean) => {
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  document.execCommand = vi.fn(() => byHand);
};
afterEach(() => vi.unstubAllGlobals());

it("still copies when the browser refuses the new way", async () => {
  browser(() => Promise.reject(new DOMException("", "NotAllowedError")), true);
  expect(await toClipboard("a@x.example")).toBe(false);
  expect(document.execCommand).toHaveBeenCalledWith("copy");
  expect(document.querySelector("textarea")).toBeNull();
});

it("says in a sentence that copying failed", async () => {
  browser(() => Promise.reject(new DOMException("", "NotAllowedError")), false);
  copy("a@x.example");
  await vi.waitFor(() => expect(notices.toastOpen).toBe(true));
  expect(notices.toast.text).toMatch(/^[A-Z].* /);
});
