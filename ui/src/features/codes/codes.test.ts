import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { CallError, use, type Event as News, type Mail, type MailRow } from "$lib/api";
import { notices } from "$lib/state/notices.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { codes, fresh, halves, spelled } = await import("./codes.svelte");

const mail = (id: number, more: Partial<MailRow> = {}) => ({ id, account: "a", unread: true, date: Date.now(), ...more }) as Mail;
const listeners: ((event: News) => void)[] = [];
let mails: Mail[];
let copy: ReturnType<typeof vi.fn>;
let offline: boolean;
let slow: Record<number, number>;
let copiedOutside: (mail: number) => void;

const tell = async (event: News) => {
  for (const listener of listeners) listener(event);
  await vi.advanceTimersByTimeAsync(0);
};
const arrive = (...ids: number[]) => tell({ kind: "mail_arrived", account: "a", ids });

beforeEach(() => {
  vi.useFakeTimers();
  listeners.length = 0;
  copy = vi.fn(() => Promise.resolve(true));
  [offline, slow] = [false, {}];
  use({
    platform: "android",
    call: async (_, { id }: { id: number }) => {
      if (slow[id]) await new Promise((done) => setTimeout(done, slow[id]));
      if (offline) throw new CallError({ code: "offline" });
      const found = mails.find((one) => one.id === id);
      if (!found) throw new CallError({ code: "not_found" });
      return found;
    },
    listen: (listener) => {
      listeners.push(listener);
      return () => {};
    },
    openLink: async () => {},
    saveFile: async () => {},
    phone: { copy, onCopied: (listener: (mail: number) => void) => (copiedOutside = listener) } as never,
  });
  codes.close();
  codes.copied = null;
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

it("does not wait for a long mail, and never goes back to an older code", async () => {
  const now = Date.now();
  mails = [mail(1, { code: "111111", date: now - 60_000 }), mail(2, { code: "222222", date: now }), mail(3)];
  slow = { 1: 3000, 3: 60_000 };
  await arrive(1, 2, 3);
  expect(codes.arrived?.code).toBe("222222");
  await vi.advanceTimersByTimeAsync(4000);
  expect(codes.arrived?.code).toBe("222222");
  codes.close();
  await arrive(1);
  await vi.advanceTimersByTimeAsync(4000);
  expect(codes.arrived?.code).toBe("111111");
  expect(codes.open).toBe(true);
});

it("goes when the code is copied", async () => {
  mails = [mail(1, { code: "482913" }), mail(2, { code: "222222" })];
  await arrive(1);
  await codes.copy(codes.arrived!);
  expect(copy).toHaveBeenCalledWith("482913", true);
  expect(codes.copied).toBe(1);
  // Another one from the list right after it does not keep the card.
  await vi.advanceTimersByTimeAsync(1000);
  await codes.copy(mails[1]!);
  await vi.advanceTimersByTimeAsync(1100);
  expect(codes.open).toBe(false);
  expect(codes.copied).toBe(2);
  await vi.advanceTimersByTimeAsync(1000);
  expect(codes.copied).toBeNull();
});

it("goes when the code was copied from the notification, also when that was faster", async () => {
  mails = [mail(1, { code: "482913" }), mail(2, { code: "222222" })];
  await arrive(1);
  copiedOutside(1);
  expect(codes.open).toBe(false);
  slow = { 2: 1000 };
  await arrive(2);
  copiedOutside(2);
  await vi.advanceTimersByTimeAsync(1100);
  expect(codes.open).toBe(false);
});

it("goes when the mail is read or deleted anywhere, and by itself after a while", async () => {
  const changed = () => tell({ kind: "mail_changed", account: "a" });
  const come = async () => {
    mails = [mail(1, { code: "482913" })];
    await arrive(1);
    await changed();
    expect(codes.open).toBe(true);
  };
  await come();
  offline = true;
  await changed();
  expect(codes.open).toBe(true);
  offline = false;
  mails = [mail(1, { code: "482913", unread: false })];
  await changed();
  expect(codes.open).toBe(false);

  await come();
  mails = [mail(1, { code: "482913", folder: "bin" })];
  await changed();
  expect(codes.open).toBe(false);

  await come();
  mails = [];
  await changed();
  expect(codes.open).toBe(false);

  await come();
  await vi.advanceTimersByTimeAsync(5 * 60_000);
  expect(codes.open).toBe(false);

  // While a phone sleeps, its timers stand still.
  await come();
  vi.setSystemTime(Date.now() + 3_600_000);
  document.dispatchEvent(new Event("visibilitychange"));
  expect(codes.open).toBe(false);
});

it("says that a code was copied where no button can show it", async () => {
  const say = vi.spyOn(notices, "say").mockImplementation(() => {});
  copy.mockResolvedValue(false);
  await codes.copy(mail(1, { code: "482913" }));
  expect(say).not.toHaveBeenCalled();
  await codes.copy(mail(1, { code: "482913" }), true);
  expect(say).toHaveBeenCalledOnce();
  copy.mockResolvedValue(true);
  await codes.copy(mail(1, { code: "482913" }), true);
  expect(say).toHaveBeenCalledOnce();
});

it("says so when copying fails", async () => {
  const fail = vi.spyOn(notices, "fail").mockImplementation(() => {});
  copy.mockRejectedValue(new Error("no"));
  await codes.copy(mail(1, { code: "482913" }));
  expect(fail).toHaveBeenCalledOnce();
  expect(codes.copied).toBeNull();
});
