import { createRawSnippet, flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { holds, menu } = await import("$lib/state/menu.svelte");
const { default: Swipe } = await import("./Swipe.svelte");

const children = createRawSnippet(() => ({ render: () => `<button>Mail</button>` }));
const archive = { text: "Archive", icon: "archive" as const, tone: "accent" as const, leaves: true, act: vi.fn() };
const read = { text: "Read", icon: "mailopen" as const, tone: "calm" as const, act: vi.fn() };
let row: HTMLElement;
let gone: () => unknown;

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(400);
  archive.act.mockReset();
  read.act.mockReset();
  const app = mount(Swipe, { target: document.body, props: { right: archive, left: read, children } });
  gone = () => unmount(app);
  row = document.querySelector(".swipe")!;
});
afterEach(() => {
  menu.close();
  gone();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const finger = (type: string, x: number, y = 0, more: PointerEventInit = {}) => {
  const event = new PointerEvent(type, {
    bubbles: true,
    cancelable: true,
    pointerId: 1,
    pointerType: "touch",
    isPrimary: true,
    clientX: x,
    clientY: y,
    ...more,
  });
  row.querySelector("button")!.dispatchEvent(event);
  flushSync();
};
const pull = (to: number, more?: PointerEventInit) => {
  finger("pointerdown", 200, 0, more);
  for (const part of [0.1, 0.5, 1]) finger("pointermove", 200 + to * part, 0, more);
};
const under = () => row.querySelector<HTMLElement>(".under");

it("shows what will happen, and does it only when the row came far enough", () => {
  pull(80);
  expect(under()?.textContent?.trim()).toBe("Archive");
  expect(under()?.dataset.on).toBe("false");
  finger("pointerup", 280);
  expect(archive.act).not.toHaveBeenCalled();
  expect(row.dataset.away).toBe("false");

  pull(-200);
  expect(under()?.textContent?.trim()).toBe("Read");
  expect(under()?.dataset.on).toBe("true");
  finger("pointermove", 180);
  expect(under()?.dataset.on).toBe("false");
  finger("pointermove", 0);
  finger("pointerup", 0);
  expect(read.act).toHaveBeenCalledOnce();
  expect(row.dataset.away).toBe("false");
});

it("slides out a row that leaves, and brings it back when that fails", async () => {
  let refuse!: () => void;
  archive.act.mockReturnValue(new Promise<void>((done) => (refuse = done)));
  pull(200);
  finger("pointerup", 400);
  expect(row.dataset.gone).toBe("true");
  await vi.advanceTimersByTimeAsync(200);
  expect(archive.act).toHaveBeenCalledOnce();
  expect(row.dataset.away).toBe("true");
  refuse();
  await vi.advanceTimersByTimeAsync(0);
  flushSync();
  expect(row.dataset.away).toBe("false");
});

it("leaves scrolling, the long press and a lost finger alone", () => {
  finger("pointerdown", 200);
  finger("pointermove", 205, 40);
  finger("pointermove", 400, 40);
  expect(row.dataset.away).toBe("false");

  const stop = holds(() => [[{ text: "Star", icon: "star", act: () => {} }]])(row.querySelector("button")!) as () => void;
  finger("pointerdown", 200);
  vi.advanceTimersByTime(600);
  expect(menu.open).toBe(true);
  finger("pointermove", 400);
  expect(row.dataset.away).toBe("false");
  menu.close();
  stop();

  pull(200);
  finger("pointercancel", 400);
  expect(row.dataset.away).toBe("false");
  expect(archive.act).not.toHaveBeenCalled();
});

it("can be pulled with the mouse", () => {
  pull(-200, { pointerType: "mouse", buttons: 1 });
  finger("pointerup", 0, 0, { pointerType: "mouse" });
  expect(read.act).toHaveBeenCalledOnce();
});

it("does not open the row that was pulled", () => {
  const open = vi.fn();
  row.querySelector("button")!.addEventListener("click", open);
  const click = () => row.querySelector("button")!.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
  pull(60);
  finger("pointerup", 260);
  click();
  expect(open).not.toHaveBeenCalled();
  click();
  expect(open).toHaveBeenCalledOnce();

  // A keyboard has nothing to do with the pull before it.
  pull(60);
  finger("pointerup", 260);
  row.querySelector("button")!.click();
  expect(open).toHaveBeenCalledTimes(2);
});

it("follows a quick thumb, which moves at a slant", async () => {
  finger("pointerdown", 200);
  finger("pointermove", 230, 12);
  finger("pointermove", 375, 70);
  finger("pointerup", 375, 70);
  await vi.advanceTimersByTimeAsync(200);
  expect(archive.act).toHaveBeenCalledOnce();
});
