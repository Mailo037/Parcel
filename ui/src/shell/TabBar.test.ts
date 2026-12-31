import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { place } from "$lib/state/place.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
  window.ResizeObserver ??= class {
    observe() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver;
});
const { menu } = await import("$lib/state/menu.svelte");
const { default: TabBar } = await import("./TabBar.svelte");

let dock: HTMLElement;
let tabs: HTMLElement[];
let gone: () => unknown;
let time = 0;
const onagain = vi.fn();

beforeEach(() => {
  // Every tab is 100 wide, from the left.
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(100);
  vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function (this: HTMLElement) {
    return 100 * [...this.parentElement!.querySelectorAll("button")].indexOf(this as HTMLButtonElement);
  });
  place.page = "mail";
  place.go("inbox");
  const app = mount(TabBar, { target: document.body, props: { onagain } });
  gone = () => unmount(app);
  flushSync();
  dock = document.querySelector(".dock")!;
  tabs = [...dock.querySelectorAll("button")];
});
afterEach(() => {
  menu.close();
  onagain.mockClear();
  gone();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const send = (type: string, x: number, pause = 200) => {
  const event = new PointerEvent(type, {
    bubbles: true,
    cancelable: true,
    pointerId: 1,
    pointerType: "touch",
    isPrimary: true,
    clientX: x,
  });
  Object.defineProperty(event, "timeStamp", { value: (time += pause) });
  tabs[Math.max(0, Math.min(tabs.length - 1, Math.floor(x / 100)))]!.dispatchEvent(event);
  flushSync();
};
const lit = () => tabs.findIndex((tab) => tab.dataset.on === "true");
const edge = (name: string) => parseFloat(dock.querySelector<HTMLElement>(".pon")!.style.getPropertyValue(name));
const mark = () => edge("--ml");
const width = () => edge("--mr") - mark();

it("takes the mark along with the finger, and opens the tab when it lets go", () => {
  expect(mark()).toBe(0);
  send("pointerdown", 50);
  send("pointermove", 66);
  send("pointermove", 106);
  expect(mark()).toBe(40);
  expect(lit()).toBe(0);
  send("pointermove", 146);
  expect(mark()).toBe(80);
  expect(lit()).toBe(1);
  // Nothing opens on the way, and a screen reader still hears where the person is.
  expect(place.folder).toBe("inbox");
  expect(tabs[0]!.getAttribute("aria-current")).toBe("page");
  send("pointerup", 146);
  expect(place.folder).toBe("scheduled");
  // The tabs stand beside each other, so the list comes from the side.
  expect(place.axis).toBe("x");
  expect(mark()).toBe(100);
  expect(dock.dataset.drag).toBeUndefined();
});

it("gives way at its ends and never leaves the bar", () => {
  const end = 100 * tabs.length;
  send("pointerdown", 50);
  send("pointermove", 66);
  send("pointermove", end + 500);
  expect(mark() + width()).toBeCloseTo(end);
  expect(width()).toBeGreaterThan(80);
  send("pointermove", -500);
  expect(mark()).toBeCloseTo(0);
  expect(width()).toBeLessThan(100);
  send("pointerup", -500);
  expect(place.folder).toBe("inbox");
  expect([mark(), width()]).toEqual([0, 100]);
});

it("goes on by one tab with a flick", () => {
  send("pointerdown", 50, 20);
  send("pointermove", 66, 20);
  send("pointermove", 96, 20);
  send("pointerup", 96, 20);
  expect(place.folder).toBe("scheduled");
});

it("comes to a finger that takes hold of another tab", () => {
  send("pointerdown", 150);
  send("pointermove", 134);
  expect(dock.dataset.drag).toBe("catch");
  expect(lit()).toBe(1);
  send("pointerup", 134);
  expect(place.folder).toBe("scheduled");
});

it("stays where it was when the system takes the finger or a menu is open", () => {
  send("pointerdown", 50);
  send("pointermove", 66);
  send("pointermove", 166);
  send("pointercancel", 166);
  expect(place.folder).toBe("inbox");
  expect(mark()).toBe(0);

  vi.useFakeTimers();
  send("pointerdown", 50);
  vi.advanceTimersByTime(600);
  expect(menu.open).toBe(true);
  send("pointermove", 166);
  expect(mark()).toBe(0);
  expect(dock.dataset.drag).toBeUndefined();
});

it("leaves nothing behind when it goes away under the finger", async () => {
  vi.useFakeTimers();
  send("pointerdown", 150);
  send("pointermove", 134);
  gone();
  await vi.advanceTimersByTimeAsync(300);
  gone = () => {};
});

it("leads to the start of the list with a tap on the tab that is open already", () => {
  tabs[0]!.click();
  expect(onagain).toHaveBeenCalledOnce();
  tabs[1]!.click();
  expect(onagain).toHaveBeenCalledOnce();
  expect(place.folder).not.toBe("inbox");
});
