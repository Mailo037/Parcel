import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { drags, give } = await import("./drag");
const { holds, menu } = await import("$lib/state/menu.svelte");
const { default: Grip } = await import("./Grip.svelte");
const { default: PullRefresh } = await import("./PullRefresh.svelte");

let end: (() => void)[] = [];
let time = 0;

/** A finger, or the mouse, that takes this many milliseconds for every step. */
const send = (el: Element, type: string, x: number, y: number, more: PointerEventInit = {}, pause = 20) => {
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
  Object.defineProperty(event, "timeStamp", { value: (time += pause) });
  el.dispatchEvent(event);
  flushSync();
};
const pull = (el: Element, x: number, y: number, more?: PointerEventInit, pause = 20) => {
  send(el, "pointerdown", 0, 0, more);
  for (const part of [0.25, 0.5, 0.75, 1]) send(el, "pointermove", x * part, y * part, more, pause);
};
const letGo = (el: Element, x: number, y: number, pause = 20) => send(el, "pointerup", x, y, {}, pause);
const add = (html: string) => {
  document.body.innerHTML = html;
  return document.body.firstElementChild as HTMLElement;
};

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(400);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(400);
});
afterEach(() => {
  end.forEach((stop) => stop());
  end = [];
  menu.close();
  document.body.innerHTML = "";
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const dragged = (el: HTMLElement, axis: "x" | "y", may?: () => boolean) => {
  const seen = { move: vi.fn(), end: vi.fn() };
  end.push(drags({ axis, may, ...seen })(el) as () => void);
  return seen;
};

it("follows the finger in its own direction only", () => {
  const el = add("<div></div>");
  const { move, end } = dragged(el, "x");
  pull(el, 20, 200);
  letGo(el, 20, 200);
  expect(move).not.toHaveBeenCalled();
  expect(end).not.toHaveBeenCalled();

  pull(el, 200, 20);
  // The first step is not a jump.
  expect(move.mock.calls.map(([way]) => way)).toEqual([34, 84, 134, 184]);
  letGo(el, 200, 20);
  expect(end).toHaveBeenCalledExactlyOnceWith(184, 2.5, false);
});

it("knows a flick from a finger that rested", () => {
  const el = add("<div></div>");
  const { end } = dragged(el, "y");
  pull(el, 0, 80, {}, 400);
  letGo(el, 0, 80);
  expect(end.mock.lastCall?.[1]).toBeLessThan(0.4);
  pull(el, 0, 80);
  letGo(el, 0, 80, 300);
  expect(end.mock.lastCall?.[1]).toBe(0);
  pull(el, 0, 80);
  send(el, "pointercancel", 0, 80);
  expect(end.mock.lastCall).toEqual([0, 0, true]);
});

it("takes the main button of the mouse, and notices when it let go outside", () => {
  const el = add("<div></div>");
  const { move, end } = dragged(el, "x");
  pull(el, 100, 0, { pointerType: "mouse", button: 2, buttons: 2 });
  expect(move).not.toHaveBeenCalled();
  pull(el, 100, 0, { pointerType: "mouse", buttons: 1 });
  expect(move).toHaveBeenCalled();
  send(el, "pointermove", 150, 0, { pointerType: "mouse", buttons: 0 });
  expect(end).toHaveBeenCalledExactlyOnceWith(0, 0, true);
});

it("gives a finger to one thing at a time, and to no menu while it drags", () => {
  vi.useFakeTimers();
  const outer = add("<div><div></div></div>");
  const inner = outer.firstElementChild as HTMLElement;
  const up = dragged(outer, "y");
  const aside = dragged(inner, "x");
  end.push(holds(() => [[{ text: "Star", icon: "star", act: () => {} }]])(inner) as () => void);

  send(inner, "pointerdown", 0, 0);
  send(inner, "pointermove", 2, 6);
  vi.advanceTimersByTime(600);
  expect(menu.open).toBe(false);
  send(inner, "pointermove", 90, 8);
  expect(up.move).toHaveBeenCalled();
  expect(aside.move).not.toHaveBeenCalled();
  letGo(inner, 90, 8);

  pull(inner, 90, 8);
  expect(aside.move).toHaveBeenCalled();
  expect(up.end).toHaveBeenCalledOnce();
  letGo(inner, 90, 8);
});

it("is not a click where the finger lets go, but keeps the keyboard", () => {
  const el = add("<div><button>Mail</button></div>");
  const button = el.querySelector("button")!;
  const click = vi.fn();
  button.addEventListener("click", click);
  dragged(el, "x");
  pull(button, 80, 0);
  letGo(button, 80, 0);
  button.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail: 1 }));
  expect(click).not.toHaveBeenCalled();
  pull(button, 80, 0);
  letGo(button, 80, 0);
  button.click();
  expect(click).toHaveBeenCalledOnce();
});

it("gives way less and less", () => {
  expect(give(0, 20)).toBe(0);
  expect(give(20, 20)).toBe(10);
  expect(give(-20, 20)).toBe(-10);
  expect(give(1e6, 20)).toBeLessThan(20);
});

/** A dark ground and the sheet on it, as they lie in the page. */
function sheet(up = false) {
  add(`<b></b>`);
  const el = document.createElement("section");
  el.dataset.open = "true";
  el.innerHTML = `<div style="overflow-y: auto"><button>Archive</button></div>`;
  document.body.append(el);
  const onclose = vi.fn(() => (el.dataset.open = "false"));
  const app = mount(Grip, { target: el, props: { up, onclose } });
  flushSync();
  end.push(() => void unmount(app));
  const list = el.querySelector("div")!;
  return { el, dim: document.querySelector("b")!, onclose, list, item: el.querySelector("button")!, grip: el.querySelector(".grip")! };
}

it("pulls a sheet down and closes it", async () => {
  vi.useFakeTimers();
  const { el, dim, onclose, item } = sheet();
  pull(item, 0, 116, {}, 200);
  expect(el.style.transform).toBe("translateY(100px)");
  expect(dim.style.opacity).toBe("0.75");
  letGo(item, 0, 116, 200);
  expect(onclose).not.toHaveBeenCalled();
  expect(el.style.transform + dim.style.opacity).toBe("");

  pull(item, 0, 216, {}, 200);
  letGo(item, 0, 216, 200);
  expect(onclose).toHaveBeenCalledOnce();
  expect(el.style.transform).toBe("translateY(100%)");
  await vi.advanceTimersByTimeAsync(300);
  expect(el.style.transform + dim.style.opacity).toBe("");
});

it("closes with a flick, and stays after a flick back", () => {
  const { el, onclose, item } = sheet();
  pull(item, 0, 60);
  letGo(item, 0, 60);
  expect(onclose).toHaveBeenCalledOnce();

  el.dataset.open = "true";
  pull(item, 0, 260, {}, 200);
  send(item, "pointermove", 0, 200, {}, 40);
  letGo(item, 0, 200);
  expect(onclose).toHaveBeenCalledOnce();
});

it("leaves a sheet alone that goes up, scrolls, or has a mouse on its words", () => {
  const { el, onclose, item, list, grip } = sheet();
  pull(item, 0, -200);
  letGo(item, 0, -200);
  Object.defineProperties(list, { scrollHeight: { value: 900 }, clientHeight: { value: 300 } });
  list.scrollTop = 40;
  pull(item, 0, 300);
  letGo(item, 0, 300);
  list.scrollTop = 0;
  pull(item, 0, 300, { pointerType: "mouse", buttons: 1 });
  expect(el.style.transform).toBe("");
  expect(onclose).not.toHaveBeenCalled();
  letGo(item, 0, 300);

  pull(grip, 0, 300, { pointerType: "mouse", buttons: 1 });
  letGo(grip, 0, 300);
  expect(onclose).toHaveBeenCalledOnce();
});

it("brings a sheet back that has a reason to stay", async () => {
  const { el, onclose, item } = sheet();
  onclose.mockImplementation(() => "");
  pull(item, 0, 300);
  letGo(item, 0, 300);
  await vi.waitFor(() => expect(el.style.transform).toBe(""));
  expect(onclose).toHaveBeenCalledOnce();
});

it("pushes up what came from the top", () => {
  const { onclose, item } = sheet(true);
  pull(item, 0, 300);
  letGo(item, 0, 300);
  expect(onclose).not.toHaveBeenCalled();
  pull(item, 0, -300);
  letGo(item, 0, -300);
  expect(onclose).toHaveBeenCalledOnce();
});

it("looks for something new when the list comes down far enough", () => {
  const box = add(`<div><div class="scroll"><button>Mail</button></div></div>`);
  const list = box.querySelector<HTMLElement>(".scroll")!;
  const item = box.querySelector("button")!;
  const act = vi.fn();
  const app = mount(PullRefresh, { target: box, anchor: list, props: { busy: false, act } });
  end.push(() => void unmount(app));
  flushSync();
  const sign = box.querySelector<HTMLElement>(".fresh")!;

  pull(item, 0, 60);
  expect(list.style.transform).toMatch(/^translateY\(3\d/);
  expect(sign.dataset.on).toBe("false");
  letGo(item, 0, 60);
  expect(list.style.transform).toBe("");
  expect(act).not.toHaveBeenCalled();

  pull(item, 0, 180);
  expect(sign.dataset.on).toBe("true");
  letGo(item, 0, 180);
  expect(act).toHaveBeenCalledOnce();

  menu.show([[{ text: "Star", icon: "star", act: () => {} }]], 0, 0);
  pull(item, 0, 180);
  letGo(item, 0, 180);
  expect(act).toHaveBeenCalledOnce();
});
