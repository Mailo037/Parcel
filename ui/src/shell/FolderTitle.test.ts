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
const { default: FolderTitle } = await import("./FolderTitle.svelte");

let title: HTMLElement;
let gone: () => unknown;
const onclick = vi.fn();
let time = 0;

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(performance, "now").mockImplementation(() => time);
  place.page = "mail";
  place.go("inbox");
  const app = mount(FolderTitle, { target: document.body, props: { open: false, bare: false, onclick } });
  gone = () => unmount(app);
  flushSync();
  title = document.querySelector(".ptitle")!;
});
afterEach(() => {
  gone();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const send = (type: string, y: number, pause: number) => {
  time += pause;
  const event = new PointerEvent(type, {
    bubbles: true,
    cancelable: true,
    pointerId: 1,
    pointerType: "touch",
    isPrimary: true,
    clientY: y,
  });
  Object.defineProperty(event, "timeStamp", { value: time });
  title.dispatchEvent(event);
  flushSync();
};
/** A finger goes up or down by so much, in steps that take this long. */
const turn = (way: number, pause: number, lets = true) => {
  send("pointerdown", 0, 1000);
  for (let step = 1; step <= 5; step += 1) send("pointermove", (way * step) / 5, pause);
  if (lets) send("pointerup", way, 10);
};
const name = () => title.querySelector(".turn")!.textContent.trim();
const aimed = () => title.querySelector('.wheel [data-on="true"]')?.textContent.trim();

it("turns through the folders with the finger, and opens the one in the middle", () => {
  turn(-16 - 72, 100, false);
  expect(aimed()).toBe("Scheduled");
  expect(place.folder).toBe("inbox");
  send("pointerup", -88, 200);
  expect(place.folder).toBe("scheduled");
  expect([place.way, place.axis]).toEqual([1, "y"]);
  vi.advanceTimersByTime(600);
  flushSync();
  expect(title.querySelector(".wheel")).toBeNull();
  expect(name()).toBe("Scheduled");

  turn(16 + 72, 100);
  expect(place.folder).toBe("inbox");
  expect(place.way).toBe(-1);
});

it("goes one folder on with a quick swipe, however short or long it is", () => {
  turn(-26, 10);
  expect(place.folder).toBe("starred");
  turn(-200, 10);
  expect(place.folder).toBe("scheduled");
  turn(400, 10);
  expect(place.folder).toBe("starred");
});

it("goes around: the last folder comes before the first", () => {
  turn(60, 10);
  expect(place.folder).toBe("bin");
  expect(place.way).toBe(-1);
  turn(-60, 10);
  expect(place.folder).toBe("inbox");
  expect(place.way).toBe(1);
  // Once around and no further, however far the finger goes.
  turn(2000, 200, false);
  expect(aimed()).toBe("Starred");
  send("pointerup", 2000, 200);
  expect(place.folder).toBe("starred");
});

it("stays where it is after a little way, or when the finger is taken away", () => {
  turn(-18, 100);
  expect(place.folder).toBe("inbox");
  turn(-88, 100, false);
  send("pointercancel", -88, 10);
  expect(place.folder).toBe("inbox");
  expect(aimed()).toBe("Inbox");
});

it("comes to a finger that rests, and opens what is in the middle", () => {
  turn(-16 - 108, 20, false);
  expect(aimed()).toBe("Starred");
  // No more steps from the finger, only time.
  time += 400;
  vi.advanceTimersByTime(20);
  flushSync();
  expect(aimed()).toBe("Snoozed");
  send("pointerup", -124, 10);
  expect(place.folder).toBe("snoozed");
});

it("only takes it back when the finger goes quickly to where it came from", () => {
  for (const side of [-1, 1]) {
    turn(80 * side, 100, false);
    for (const at of [60, 40, 20]) send("pointermove", at * side, 20);
    send("pointerup", 20 * side, 5);
    expect(place.folder).toBe("inbox");
  }
});

it("keeps the names on the wheel for the next swipe, also after it went around", () => {
  turn(60, 10);
  const middle = title.querySelector('.wheel [data-on="true"]');
  expect(aimed()).toBe("Bin");
  send("pointerdown", 0, 60);
  send("pointermove", 10, 10);
  expect(title.querySelector('.wheel [data-on="true"]')).toBe(middle);
  expect(middle!.isConnected).toBe(true);
  send("pointercancel", 10, 10);
});

it("opens the list and no other folder when a tap slips", () => {
  turn(-9, 3);
  expect(place.folder).toBe("inbox");
  title.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
  expect(onclick).toHaveBeenCalledOnce();
});

it("shows where somebody went before the wheel came to rest", () => {
  turn(-88, 100);
  place.go("starred");
  flushSync();
  expect(title.querySelector(".wheel")).toBeNull();
});

it("opens the list with a tap, but not after turning", () => {
  title.click();
  expect(onclick).toHaveBeenCalledOnce();
  turn(-88, 100);
  title.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
  expect(onclick).toHaveBeenCalledOnce();
});
