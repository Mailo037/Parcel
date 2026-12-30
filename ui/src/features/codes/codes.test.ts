import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { CallError, use, type Event, type Mail, type MailRow } from "$lib/api";
import { notices } from "$lib/state/notices.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { codes, fresh, halves, spelled } = await import("./codes.svelte");

const mail = (id: number, more: Partial<MailRow> = {}) => ({ id, account: "a", unread: true, date: Date.now(), ...more }) as Mail;
const listeners: ((event: Event) => void)[] = [];
let mails: Mail[];
let copy: ReturnType<typeof vi.fn>;

const tell = async (event: Event) => {
  for (const listener of listeners) listener(event);
  await vi.advanceTimersByTimeAsync(0);
};
const arrive = (...ids: number[]) => tell({ kind: "mail_arrived", account: "a", ids });

beforeEach(() => {
  vi.useFakeTimers();
  listeners.length = 0;
  copy = vi.fn(() => Promise.resolve(true));
  use({
    platform: "android",
    call: (_, { id }: { id: number }) => {
      const found = mails.find((one) => one.id === id);
      return found ? Promise.resolve(found) : Promise.reject(new CallError({ code: "not_found" }));
    },
    listen: (listener) => {
      listeners.push(listener);
      return () => {};
    },
    openLink: async () => {},
    saveFile: async () => {},
    phone: { copy } as never,
  });
  codes.close();
  codes.start();
});
afterEach(() => vi.useRealTimers());

it("shows codes as people read them", () => {
  expect(halves("482913")).toEqual(["482", "913"]);
  expect(halves("12345678")).toEqual(["1234", "5678"]);
  expect(halves("48291")).toEqual(["48291"]);
  expect(halves("G-48K2")).toEqual(["G-48K2"]);
  expect(spelled("48K")).toBe("4 8 K");
  expect(fresh(mail(1))).toBe(true);
  expect(fresh(mail(1, { date: Date.now() - 25 * 3_600_000 }))).toBe(false);
});

it("brings up the newest code that arrives, and nothing without one", async () => {
  const now = Date.now();
  mails = [mail(1), mail(2, { code: "111111", date: now - 1000 }), mail(3, { code: "222222", date: now }), mail(4)];
  await arrive(1, 4, 99);
  expect(codes.open).toBe(false);
  await arrive(1, 2, 3, 4);
  expect(codes.open).toBe(true);
  expect(codes.arrived?.code).toBe("222222");
});

it("does not bother anybody with a mail that is read or old", async () => {
  mails = [mail(1, { code: "111111", unread: false }), mail(2, { code: "222222", date: Date.now() - 3_600_000 })];
  await arrive(1, 2);
  expect(codes.open).toBe(false);
});

it("goes when the code is copied", async () => {
  mails = [mail(1, { code: "482913" })];
  await arrive(1);
  await codes.copy(codes.arrived!);
  expect(copy).toHaveBeenCalledWith("482913", true);
  expect(codes.copied).toBe(1);
  await vi.advanceTimersByTimeAsync(2100);
  expect(codes.copied).toBeNull();
  expect(codes.open).toBe(false);
});

it("goes when the mail is read or deleted anywhere, and by itself after a while", async () => {
  const changed = () => tell({ kind: "mail_changed", account: "a" });
  mails = [mail(1, { code: "482913" })];
  await arrive(1);
  await changed();
  expect(codes.open).toBe(true);
  mails = [mail(1, { code: "482913", unread: false })];
  await changed();
  expect(codes.open).toBe(false);

  mails = [mail(1, { code: "482913" })];
  await arrive(1);
  mails = [];
  await changed();
  expect(codes.open).toBe(false);

  mails = [mail(1, { code: "482913" })];
  await arrive(1);
  await vi.advanceTimersByTimeAsync(5 * 60_000);
  expect(codes.open).toBe(false);
});

it("says so when copying fails", async () => {
  const fail = vi.spyOn(notices, "fail").mockImplementation(() => {});
  copy.mockRejectedValue(new Error("no"));
  await codes.copy(mail(1, { code: "482913" }));
  expect(fail).toHaveBeenCalledOnce();
  expect(codes.copied).toBeNull();
});
