import { expect, it } from "vitest";
import { use, type Account, type Event } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { tellRefusals } from "./refused";

it("says which mailbox did not accept a change", () => {
  let tell = (_: Event): void => {};
  use({
    platform: "web",
    call: async () => null,
    listen: (listener) => {
      tell = listener;
      return () => {};
    },
    openLink: async () => {},
    saveFile: () => Promise.resolve(true),
    readFile: () => Promise.resolve(new Blob()),
    saveData: () => Promise.resolve(true),
  });
  mailboxes.all = [{ id: "studio", name: "Studio" } as Account];
  tellRefusals();
  tell({ kind: "feature", name: "codes", data: { kind: "refused", account: "studio", ids: [1] } });
  tell({ kind: "feature", name: "mail", data: { kind: "refused", account: "gone", ids: [1] } });
  expect(notices.toastOpen).toBe(false);
  tell({ kind: "feature", name: "mail", data: { kind: "refused", account: "studio", ids: [1, 2] } });
  expect(notices.toast).toEqual({ text: "Studio did not accept a change, so it was undone", undo: null });
});
