import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import Icon from "../Icon.svelte";
import { ICONS, type IconName } from "../icons";

/** Whether the computer of this test asks for reduced motion. `live.ts` reads it once, but looks at it again each time. */
const wishes = vi.hoisted(() => {
  const reduced = { matches: false };
  globalThis.matchMedia = (() => reduced) as unknown as typeof matchMedia;
  return reduced;
});

let app: Record<string, unknown> | undefined;

function show(name: IconName, on?: boolean, place = "button") {
  const target = document.body.appendChild(document.createElement(place));
  const props = $state({ name, on });
  app = mount(Icon, { target, props });
  flushSync();
  const svg = target.querySelector("svg")!;
  const paths = () => [...svg.children].map((path) => path.getAttribute("d"));
  return { target, props, svg, paths };
}
const wait = (ms: number) => vi.advanceTimersByTime(ms);
/** Where the first part of a drawing begins, from above. */
const corner = (d: string) => Number(/^M\S+ (\S+)C/.exec(d)?.[1]);
const drawn = (name: IconName) => [ICONS[name].l, ICONS[name].f];

beforeEach(
  () => void vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance", "requestAnimationFrame", "cancelAnimationFrame"] }),
);
afterEach(() => {
  if (app) void unmount(app);
  app = undefined;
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
});
