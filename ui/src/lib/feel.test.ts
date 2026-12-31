import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { use, type Bridge, type Phone } from "$lib/api";
import { prefs } from "$lib/state/prefs.svelte";
import { feel, feelTaps } from "./feel";

const felt = vi.fn();
use({ platform: "android", phone: { feel: felt } as unknown as Phone } as Bridge);

let stop: () => void;
/** Light touches right after another one are left out. */
const pause = () => new Promise((done) => setTimeout(done, 50));

beforeEach(async () => {
  await pause();
  felt.mockClear();
  prefs.feel = true;
  stop = feelTaps();
});
afterEach(() => {
  stop();
  document.body.innerHTML = "";
});

/** A tap of a finger, which browsers send as a click with a pointer type. */
const tap = (el: Element, swallow = false) => {
  const click = new MouseEvent("click", { bubbles: true, cancelable: true });
  Object.defineProperty(click, "pointerType", { value: "touch" });
  if (swallow) el.addEventListener("click", (event) => event.preventDefault(), { once: true });
  el.dispatchEvent(click);
};
const put = (html: string) => {
  document.body.innerHTML = html;
  return document.body.firstElementChild!.querySelector("button") ?? document.body.firstElementChild!;
};

it("asks the phone and stays still when it is turned off", () => {
  feel("hold");
  expect(felt).toHaveBeenCalledWith("hold");
  prefs.feel = false;
  feel("done");
  expect(felt).toHaveBeenCalledTimes(1);
});

it("answers a button, a switch and a new choice, each in its own way", async () => {
  tap(put("<button>Go</button>"));
  await pause();
  tap(put('<button role="switch" aria-checked="false">On</button>'));
  await pause();
  tap(put('<div><button role="radio" aria-checked="true">A</button></div>'));
  await pause();
  tap(put('<div><button role="radio" aria-checked="false">B</button></div>'));
  expect(felt.mock.calls.map(([kind]) => kind as string)).toEqual(["tap", "on", "tick"]);
});

it("gives nothing for a click that a drag swallowed, or for a mouse", () => {
  tap(put("<button>Go</button>"), true);
  document.querySelector("button")!.click();
  expect(felt).not.toHaveBeenCalled();
});
