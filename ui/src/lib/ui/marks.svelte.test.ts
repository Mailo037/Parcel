import { flushSync } from "svelte";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { lasts } from "./elastic";
import { marked, puts } from "./marks.svelte";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
  // The browser of the tests plays nothing.
  Element.prototype.animate ??= (() => {}) as unknown as typeof Element.prototype.animate;
});

let resized: () => void;
let end: (() => void)[] = [];
vi.stubGlobal(
  "ResizeObserver",
  class {
    constructor(told: () => void) {
      resized = told;
    }
    observe() {}
    disconnect() {}
  },
);
afterEach(() => {
  end.splice(0).forEach((stop) => stop());
  vi.restoreAllMocks();
});

const edge = (mark: HTMLElement) => ["--ml", "--mr", "--mt", "--mb"].map((name) => mark.style.getPropertyValue(name));

/** What the browser was asked to play, and how much time has gone by since. */
let corners: string[][] = [];
let films: { frames: string[]; takes: number; play: { currentTime: number; cancel: ReturnType<typeof vi.fn>; onfinish?: () => void } }[] =
  [];
beforeEach(() => {
  films = [];
  corners = [];
  Element.prototype.animate = vi.fn((frames: Keyframe[], takes: number) => {
    const play = { currentTime: 0, cancel: vi.fn() };
    if (frames[0]!.transform) films.push({ frames: frames.map((frame) => String(frame.transform)), takes, play });
    else corners.push(frames.map((frame) => String(frame.borderRadius)));
    return play as unknown as Animation;
  }) as unknown as typeof Element.prototype.animate;
});
/** Left and right edge in every picture of a film, for a mark that is `width` wide at its goal `left`. */
const seen = ({ frames }: (typeof films)[number], left: number, width: number) =>
  frames.map((frame) => {
    const [x, , wide] = frame.match(/-?[\d.]+(e-?\d+)?/g)!.map(Number) as [number, number, number];
    return [left + x, left + x + wide * width] as const;
  });

it("stretches on its way, and takes a calmer spring for a longer one", () => {
  const mark = document.createElement("span");
  puts(mark, { left: 0, right: 80, top: 0, bottom: 40 });
  // From nowhere there is no way to show.
  expect(films).toHaveLength(0);
  puts(mark, { left: 100, right: 180, top: 0, bottom: 40 });
  expect(edge(mark)).toEqual(["100px", "180px", "0px", "40px"]);
  const way = seen(films[0]!, 100, 80);
  expect(way[0]).toEqual([0, 80]);
  expect(way.at(-1)![0]).toBeCloseTo(100, 0);
  expect(way.at(-1)![1]).toBeCloseTo(180, 0);
  expect(Math.max(...way.map(([left, right]) => right - left))).toBeGreaterThan(100);
  puts(mark, { left: 100, right: 180, top: 300, bottom: 340 });
  puts(mark, { left: 0, right: 80, top: -600, bottom: -560 });
  expect(films.map(({ takes }) => takes)).toEqual([lasts("bounce") + 50, lasts("spring") + 50, lasts("glide") + 50]);
});

it("keeps its corners round while it is stretched", () => {
  const mark = document.createElement("span");
  mark.style.borderTopLeftRadius = "12px";
  document.body.append(mark);
  puts(mark, { left: 0, right: 80, top: 0, bottom: 40 });
  puts(mark, { left: 100, right: 180, top: 0, bottom: 40 });
  const [wides, rounds] = [films[0]!.frames, corners[0]!];
  expect(rounds).toHaveLength(wides.length);
  wides.forEach((frame, index) => {
    const wide = Number(/scale\(([\d.]+)/.exec(frame)![1]);
    const [across, down] = rounds[index]!.split("/").map(parseFloat);
    expect(across! * wide).toBeCloseTo(12);
    expect(down).toBeCloseTo(12);
  });
  mark.remove();
});

it("goes on from where it is when somebody is quicker", () => {
  const mark = document.createElement("span");
  puts(mark, { left: 0, right: 80, top: 0, bottom: 40 });
  puts(mark, { left: 100, right: 180, top: 0, bottom: 40 });
  films[0]!.play.currentTime = films[0]!.takes / 6;
  puts(mark, { left: 0, right: 80, top: 0, bottom: 40 });
  expect(films[0]!.play.cancel).toHaveBeenCalled();
  const [left, right] = seen(films[1]!, 0, 80)[0]!;
  expect(left).toBeGreaterThan(5);
  expect(left).toBeLessThan(95);
  expect(right).toBeGreaterThan(left + 80);
  puts(mark, { left: 50, right: 90, top: 0, bottom: 40 }, "jumps");
  expect(films[1]!.play.cancel).toHaveBeenCalled();
  expect(films).toHaveLength(2);
});

it("glides to what is on, and is there at once when only the layout changes", () => {
  document.body.innerHTML = `<nav><span class="spot"></span><button data-on="true">A</button><button>B</button></nav>`;
  const box = document.body.firstElementChild as HTMLElement;
  const [mark, ...buttons] = box.children as unknown as HTMLElement[];
  let wide = 50;
  let start = 0;
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(() => wide);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(20);
  vi.spyOn(HTMLElement.prototype, "offsetParent", "get").mockReturnValue(box);
  vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockReturnValue(0);
  vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function (this: HTMLElement) {
    return start + buttons.indexOf(this) * wide;
  });

  let on = $state(0);
  end.push(
    $effect.root(() => {
      end.push(marked(() => on)(box) as () => void);
    }),
  );
  flushSync();
  expect([edge(mark!)[0], films.length]).toEqual(["0px", 0]);
  expect(mark!.dataset.show).toBe("true");

  const first = performance.now();
  buttons[0]!.dataset.on = "false";
  buttons[1]!.dataset.on = "true";
  on = 1;
  flushSync();
  expect([edge(mark!)[0], films.length]).toEqual(["50px", 1]);
  // It never swings over the ends of the row.
  const way = seen(films[0]!, 50, 50);
  expect(Math.max(...way.map(([, right]) => right))).toBeCloseTo(100);

  // Somebody goes through all of them quickly, also on a computer that is slow right now.
  const later = vi.spyOn(performance, "now").mockReturnValue(first + 100);
  buttons[1]!.dataset.on = "false";
  buttons[0]!.dataset.on = "true";
  on = 0;
  flushSync();
  expect([edge(mark!)[0], films.length]).toEqual(["0px", 1]);
  later.mockReturnValue(performance.now() + 1000);
  buttons[0]!.dataset.on = "false";
  buttons[1]!.dataset.on = "true";
  on = 1;
  flushSync();
  expect([edge(mark!)[0], films.length]).toEqual(["50px", 2]);

  start = 10;
  resized();
  // Nothing has changed.
  resized();
  expect([edge(mark!)[0], films.length]).toEqual(["60px", 2]);

  // The box is hidden. When it comes back, the mark is simply there.
  wide = 0;
  resized();
  expect(mark!.dataset.show).toBe("false");
  wide = 50;
  buttons[1]!.dataset.on = "false";
  buttons[0]!.dataset.on = "true";
  on = 0;
  flushSync();
  expect([edge(mark!)[0], films.length]).toEqual(["10px", 2]);
});
