import { expect, it, vi } from "vitest";

const call = vi.hoisted(() => vi.fn());
vi.mock("$lib/api", async (original) => ({ ...(await original<object>()), call }));

it("remembers why the mailboxes did not come until they do", async () => {
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener: () => {} }));
  const { mailboxes } = await import("./mailboxes.svelte");
  call.mockRejectedValue({ code: "storage" });
  await expect(mailboxes.refresh()).rejects.toMatchObject({ code: "storage" });
  expect([mailboxes.loaded, mailboxes.failed?.code]).toEqual([false, "storage"]);

  call.mockResolvedValue([]);
  await mailboxes.refresh();
  expect([mailboxes.loaded, mailboxes.failed]).toEqual([true, null]);

  // What is on screen already is still good.
  call.mockRejectedValue({ code: "storage" });
  await expect(mailboxes.refresh()).rejects.toBeDefined();
  expect(mailboxes.failed).toBeNull();
});
