import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Icon from "../Icon.svelte";
import { ICONS, type IconName } from "../icons";
import { greet, nudge, stir, time } from "./live";
import { MOTIONS } from "./motions";
import { read } from "./path";

/** Whether the computer of this test asks for reduced motion. `live.ts` reads it once, but looks at it again each time. */
const wishes = vi.hoisted(() => {
  const reduced = { matches: false };
  globalThis.matchMedia = (() => reduced) as unknown as typeof matchMedia;
  return reduced;
});

const apps: Record<string, unknown>[] = [];

function show(name: IconName, on?: boolean, parent: Element = document.body) {
  const target = parent.appendChild(document.createElement("button"));
  const props = $state({ name, on });
  apps.push(mount(Icon, { target, props }));
  flushSync();
  const svg = target.querySelector("svg")!;
  const paths = () => [...svg.children].map((path) => path.getAttribute("d"));
  return { target, props, svg, paths };
}
const wait = (ms: number) => vi.advanceTimersByTime(ms);
/** Where the first part of a drawing begins, from above. */
const corner = (d: string) => Number(/^M\S+ (\S+)C/.exec(d)?.[1]);
/** The highest point of a drawing. */
const highest = (d: string) => Math.min(...read(d).flatMap(({ at }) => at.filter((_, i) => i % 2)));
const drawn = (name: IconName) => [ICONS[name].l, ICONS[name].f];

beforeEach(
  () => void vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance", "requestAnimationFrame", "cancelAnimationFrame"] }),
);
afterEach(() => {
  for (const app of apps.splice(0)) void unmount(app);
  // The last picture that was asked for, so that the next test starts with a clock that stands still.
  wait(50);
  wishes.matches = false;
  document.body.replaceChildren();
  vi.useRealTimers();
});

describe("an icon on the screen", () => {
  it("stands still until its button is pressed, moves and comes to rest", () => {
    const { target, paths } = show("bin");
    wait(500);
    expect(paths()).toEqual(drawn("bin"));
    target.click();
    wait(150);
    expect(paths()).not.toEqual(drawn("bin"));
    wait(3000);
    expect(paths()).toEqual(drawn("bin"));
    expect(vi.getTimerCount()).toBe(0);
  });

  it("moves when somebody points at it, but not when the mouse only passes by", () => {
    const { target, paths } = show("bin");
    const over = (where: Element) =>
      where.dispatchEvent(Object.assign(new Event("pointerover", { bubbles: true }), { pointerType: "mouse" }));
    over(target);
    wait(20);
    over(document.body);
    wait(150);
    expect(paths()).toEqual(drawn("bin"));
    over(target);
    wait(200);
    expect(paths()).not.toEqual(drawn("bin"));
  });

  it("moves when a finger comes down on it, but not when the finger only starts to scroll", () => {
    const { target, paths } = show("bin");
    const touch = (kind: string) =>
      target.dispatchEvent(Object.assign(new Event(kind, { bubbles: true }), { pointerType: "touch", isPrimary: true }));
    touch("pointerdown");
    wait(20);
    touch("pointercancel");
    wait(150);
    expect(paths()).toEqual(drawn("bin"));
    touch("pointerdown");
    wait(150);
    expect(paths()).not.toEqual(drawn("bin"));
    touch("pointerup");
    target.click();
    wait(3000);
    expect(paths()).toEqual(drawn("bin"));
    expect(vi.getTimerCount()).toBe(0);
  });

  it("moves where a finger reached something without a click, but not as a sign in a line of text", () => {
    const place = document.body.appendChild(document.createElement("div"));
    const { paths } = show("archive", undefined, place);
    const sign = place.appendChild(document.createElement("span"));
    sign.className = "ico";
    const small = show("star", false, sign);
    stir(place);
    wait(150);
    expect(paths()).not.toEqual(drawn("archive"));
    expect(small.paths()).toEqual(drawn("star"));
  });

  it("keeps still for people who want less motion", () => {
    wishes.matches = true;
    const { target, paths } = show("bin");
    target.click();
    wait(150);
    expect(paths()).toEqual(drawn("bin"));
  });

  it("keeps still in a button that cannot be pressed", () => {
    const { target, paths } = show("bin");
    target.setAttribute("aria-disabled", "true");
    target.click();
    wait(150);
    expect(paths()).toEqual(drawn("bin"));
  });

  it("fills when it is switched on, and is empty again when it is switched off", () => {
    const { target, props, paths } = show("star", false);
    expect(paths()).toEqual([ICONS.star.l, ""]);
    target.click();
    props.on = true;
    flushSync();
    wait(300);
    // The star itself and five sparks around it.
    expect(paths()[1]!.match(/M/g)).toHaveLength(6);
    wait(3000);
    expect(paths()).toEqual([ICONS.star.l, ICONS.star.l]);
    props.on = false;
    flushSync();
    wait(3000);
    expect(paths()).toEqual([ICONS.star.l, ""]);
  });

  it("throws no sparks when only another mail is shown", () => {
    const { props, paths } = show("star", false);
    props.on = true;
    flushSync();
    wait(300);
    expect(paths()[1]!.match(/M/g)).toHaveLength(1);
  });

  it("turns into a related icon, also when it changes its mind on the way", () => {
    const { props, paths } = show("max");
    props.name = "restore";
    flushSync();
    wait(100);
    const between = paths();
    expect(between).not.toEqual(drawn("max"));
    expect(between).not.toEqual(drawn("restore"));
    props.name = "max";
    flushSync();
    // It turns back from where it is.
    expect(corner(paths()[0]!)).toBeCloseTo(corner(between[0]!), 0);
    wait(3000);
    expect(paths()).toEqual(drawn("max"));
  });

  it("becomes any other icon", () => {
    const { props, svg, paths } = show("bin");
    props.name = "send";
    flushSync();
    wait(3000);
    expect(paths()).toEqual(drawn("send"));
    expect(svg.dataset.icon).toBe("send");
    expect(svg.hasAttribute("data-flip")).toBe(true);
  });

  it("goes on from where it is when somebody clicks after pointing at it", () => {
    const { target, props, paths } = show("show");
    target.click();
    wait(432);
    const pointed = paths();
    expect(pointed).not.toEqual(drawn("show"));
    props.name = "hide";
    flushSync();
    // The lids are still nearly closed.
    expect(highest(paths()[0]!)).toBeCloseTo(highest(pointed[0]!), 0);
    wait(3000);
    expect(paths()).toEqual(drawn("hide"));
  });

  it("comes to rest without a jump when it turns back while it still moved", () => {
    const { target, props, paths } = show("show");
    target.click();
    wait(432);
    props.name = "hide";
    flushSync();
    wait(224);
    props.name = "show";
    flushSync();
    let [last, step] = [highest(paths()[0]!), 0];
    for (let time = 0; time < 3000; time += 16) {
      wait(16);
      const now = highest(paths()[0]!);
      step = Math.max(step, Math.abs(now - last));
      last = now;
    }
    expect(paths()).toEqual(drawn("show"));
    expect(step).toBeLessThan(1.5);
  });

  it("does not fade for people who want less motion when nothing changes", () => {
    wishes.matches = true;
    const { props, svg } = show("filter", false);
    const fade = vi.fn();
    svg.animate = fade;
    props.on = true;
    flushSync();
    expect(fade).not.toHaveBeenCalled();
  });

  it("is still full when motion is allowed again", () => {
    wishes.matches = true;
    const { target, props, paths } = show("star", false);
    props.on = true;
    flushSync();
    wishes.matches = false;
    target.dispatchEvent(Object.assign(new Event("pointerover", { bubbles: true }), { pointerType: "mouse" }));
    wait(200);
    expect(paths()[0]).not.toBe(ICONS.star.l);
    expect(paths()[1]).not.toBe("");
  });

  it("moves when the keyboard reaches it, but not when the focus comes back by itself", () => {
    const { target, paths } = show("gear");
    target.focus();
    wait(150);
    expect(paths()).toEqual(drawn("gear"));
    target.blur();
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
    target.focus();
    wait(150);
    expect(paths()).not.toEqual(drawn("gear"));
  });

  it("tells about news only in the navigation", () => {
    const button = show("inbox");
    const place = show("inbox", undefined, document.body.appendChild(document.createElement("nav")));
    nudge("inbox");
    wait(200);
    expect(button.paths()).toEqual(drawn("inbox"));
    expect(place.paths()).not.toEqual(drawn("inbox"));
  });

  it("warns when it can be seen, not behind a closed sheet", () => {
    const sheet = document.body.appendChild(document.createElement("section"));
    sheet.setAttribute("inert", "");
    const { paths } = show("alert", undefined, sheet);
    wait(100);
    expect(paths()).toEqual(drawn("alert"));
    sheet.removeAttribute("inert");
    greet(sheet);
    wait(100);
    expect(paths()).not.toEqual(drawn("alert"));
  });

  it("keeps the others moving when one of them breaks", () => {
    const report = vi.fn();
    vi.stubGlobal("reportError", report);
    const [broken, fine] = [show("moon"), show("bin")];
    const draw = vi.spyOn(MOTIONS.moon, "draw");
    broken.target.click();
    fine.target.click();
    draw.mockImplementation(() => {
      throw new Error("broken");
    });
    wait(200);
    expect(report).toHaveBeenCalledOnce();
    wait(3000);
    expect(fine.paths()).toEqual(drawn("bin"));
    draw.mockRestore();
    vi.unstubAllGlobals();
  });

  it("goes on moving when the gallery changes the speed", () => {
    const { target, paths } = show("bin");
    wait(60_000);
    target.click();
    wait(100);
    time.speed = 0.5;
    wait(6000);
    expect(paths()).toEqual(drawn("bin"));
    time.speed = 1;
  });
});
