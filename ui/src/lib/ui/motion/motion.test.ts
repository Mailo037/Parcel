import { describe, expect, it } from "vitest";
import { ICONS, type IconName } from "../icons";
import { pose, readyAfter, restOf, still } from "./live";
import { morph, MOTIONS, settle, type Drawing } from "./motions";
import { cut, line, mix, pointAt, read, write, type Point, type Stroke } from "./path";
import { goals, SPRINGS, swing, way } from "./spring";

const names = Object.keys(ICONS) as IconName[];
const takes = names.flatMap((name) =>
  (["play", "on", "off"] as const).filter((take) => MOTIONS[name][take]).map((take) => [name, take] as const),
);
const endOf = (name: IconName, take: "play" | "on" | "off") =>
  Math.max(...Object.values(MOTIONS[name][take]!).map((channel) => channel!.end));

type Way = Point[];

/** A stroke as a line of short straight steps. */
function steps({ at }: Stroke): Way {
  const points: Way = [[at[0]!, at[1]!]];
  for (let i = 0; i + 7 < at.length; i += 6)
    for (const t of [0.25, 0.5, 0.75, 1]) {
      const share = [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3];
      const along = (axis: number) => share.reduce((sum, part, k) => sum + part * at[i + 2 * k + axis]!, 0);
      points.push([along(0), along(1)]);
    }
  return points;
}
const ways = ({ l, f }: Drawing): Way[] => [...l, ...f].filter(({ at }) => at.length > 0).map(steps);
const extent = (way: Way) => Math.hypot(...[0, 1].map((k) => Math.max(...way.map((p) => p[k]!)) - Math.min(...way.map((p) => p[k]!))));

/** The square of the distance from a point to a short straight line. */
function toLine([x, y]: Point, [ax, ay]: Point, [bx, by]: Point): number {
  const [dx, dy] = [bx - ax, by - ay];
  const t = Math.min(1, Math.max(0, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
  return (ax + t * dx - x) ** 2 + (ay + t * dy - y) ** 2;
}
/** How far the farthest point of one drawing is from the lines of the other one. */
function reach(from: Way[], to: Way[]): number {
  let far = 0;
  for (const point of from.flat()) {
    let near = Infinity;
    for (const way of to) for (let i = 1; i < way.length && near > far; i++) near = Math.min(near, toLine(point, way[i - 1]!, way[i]!));
    far = Math.max(far, near);
  }
  return Math.sqrt(far);
}
const apart = (a: Drawing, b: Drawing) => Math.max(reach(ways(a), ways(b)), reach(ways(b), ways(a)));
/** The same for two pictures in a row. What stands still needs no look, and what is still small may come and go. */
const jump = (a: Drawing, b: Drawing) => {
  const moved = (it: Drawing, other: Drawing) => {
    const same = new Set([...other.l, ...other.f]);
    const left = (strokes: Stroke[]) => strokes.filter((stroke) => !same.has(stroke));
    return ways({ l: left(it.l), f: left(it.f) }).filter((way) => extent(way) > 2.2);
  };
  return Math.max(reach(moved(a, b), ways(b)), reach(moved(b, a), ways(a)));
};
const resting = (name: IconName, on = false): Drawing => ({ l: read(still(name, on).l), f: read(still(name, on).f) });

describe("the drawing as points", () => {
  it("reads every icon without losing a point", () => {
    for (const name of names) {
      const strokes = [...restOf(name).l, ...restOf(name).f];
      expect(strokes.length, name).toBeGreaterThan(0);
      for (const { at } of strokes) {
        expect(at.length % 6, name).toBe(2);
        expect(at.every(Number.isFinite), name).toBe(true);
      }
    }
  });

  it("reads lines, arcs and flags without spaces", () => {
    expect(write(read("M1 2h3v4H1z"))).toBe("M1 2C2 2 3 2 4 2 4 3.333 4 4.667 4 6 3 6 2 6 1 6 1 4.667 1 3.333 1 2Z");
    const [half] = read("M4 12a8 8 0 0116 0");
    expect(half!.at.slice(-2)).toEqual([20, 12]);
    expect(pointAt(half!, 0.5)[1]).toBeCloseTo(4, 2);
  });

  it("refuses what it does not know", () => {
    expect(() => read("M1 1T4 4")).toThrow();
    expect(() => read("M1 1L4")).toThrow();
  });

  it("reads very small numbers", () => expect(read("M9 -5e-7L15 1e-7")[0]!.at.slice(-2)).toEqual([15, 1e-7]));

  it("cuts a stroke by its length, also past the start of a closed one", () => {
    const [x, y] = cut(line(0, 0, 10, 0), 0.25, 0.75).at.filter((_, i, at) => i === 0 || i === at.length - 2) as [number, number];
    expect(x).toBeCloseTo(2.5);
    expect(y).toBeCloseTo(7.5);
    const square = read("M0 0H4V4H0z")[0]!;
    const across = cut(square, 0.875, 1.125);
    expect(across.closed).toBe(false);
    expect(across.at.slice(0, 2)).toEqual([0, expect.closeTo(2)]);
    expect(across.at.slice(-2)).toEqual([expect.closeTo(2), 0]);
    expect(write([cut(square, 0.5, 0.5)])).toBe("");
  });

  it("mixes only what has the same build", () => {
    expect(() => mix(line(0, 0, 1, 1), read("M0 0H1V1")[0]!, 0.5)).toThrow();
  });
});

describe("springs", () => {
  it.each(Object.entries(SPRINGS))("%s starts gently, reaches its goal and is never even", (_, spring) => {
    expect(swing(spring, 0)).toBe(0);
    const speed = (time: number) => (swing(spring, time + 1) - swing(spring, time)) * spring.beat;
    expect(speed(0)).toBeLessThan(speed(spring.beat / 5) / 4);
    const channel = goals(spring, [0, 1]);
    expect(channel.value(channel.end)).toBeCloseTo(1, 1);
    expect(Math.abs(channel.value(channel.end) - 1)).toBeLessThan(0.02);
  });

  it("keeps its speed when it gets a new goal", () => {
    const channel = goals("bouncy", [0, 10], [100, 0]);
    const speed = (time: number) => channel.value(time + 0.5) - channel.value(time - 0.5);
    expect(speed(101)).toBeCloseTo(speed(99), 0);
    expect(speed(101)).toBeGreaterThan(0);
  });

  it("goes a way once", () => {
    const channel = way("fall", 100, 200);
    expect([0, 100, 150, 200, 900].map((time) => channel.value(time))).toEqual([0, 0, 0.25, 1, 1]);
  });
});

describe("every icon", () => {
  it.each(takes)("%s, %s: moves, never jumps and ends where it began", (name, take) => {
    const end = endOf(name, take);
    const on = (time: number) => (take === "play" ? 0 : take === "on" ? Math.min(1, time / 200) : Math.max(0, 1 - time / 200));
    const at = (time: number) => pose(name, [{ take, time }], on(time));
    expect(end).toBeGreaterThan(400);
    expect(apart(at(0), resting(name, take === "off"))).toBeLessThan(0.1);
    expect(apart(at(end), resting(name, take === "on"))).toBeLessThan(0.2);

    let [last, far] = [at(0), 0];
    const start = last;
    for (let time = 16; time < end; time += 16) {
      const now = at(time);
      expect(
        [...now.l, ...now.f].flatMap((stroke: Stroke) => stroke.at).every((n) => n > -12 && n < 36),
        `${time} ms`,
      ).toBe(true);
      expect(jump(last, now), `${time} ms`).toBeLessThan(5);
      if (time % 80 === 0) far = Math.max(far, apart(start, now));
      last = now;
    }
    expect(far).toBeGreaterThan(1);
  });

  // The gear has many points, which takes a while on a busy machine.
  it.each(names)("%s: stays whole when it is pushed again on its way", { timeout: 20_000 }, (name) => {
    const end = endOf(name, "play");
    // The largest step from one picture to the next one, after one or two pushes.
    const largest = (second = 0) => {
      const at = (time: number) => {
        const runs = [...new Set([0, second])].map((start) => ({ take: "play" as const, time: time - start }));
        return pose(name, runs.every(({ time: gone }) => gone >= end) ? [] : runs.filter(({ time: gone }) => gone >= 0));
      };
      let [step, last] = [0, at(Math.max(0, second - 24))];
      for (let time = second; time < end + second + 40; time += 24) {
        const now = at(time);
        step = Math.max(step, jump(last, now));
        last = now;
      }
      return step;
    };
    const alone = largest();
    for (let second = readyAfter(name); second < end; second += 140) expect(largest(second), `${second} ms`).toBeLessThan(alone + 2);
  });

  it.each([
    ["dense", "roomy"],
    ["max", "restore"],
    ["show", "hide"],
  ] as const)("%s turns into %s and back", (from, to) => {
    for (const [one, two] of [
      [from, to],
      [to, from],
    ] as const) {
      const draw = morph(one, two)!;
      expect(apart(draw(restOf, 0), resting(one))).toBeLessThan(0.1);
      expect(apart(draw(restOf, 1), resting(two))).toBeLessThan(0.1);
      // The spring swings a little past its goal and back, and then nothing small may stand beside the icon.
      for (const part of [-0.02, 0.02, 0.98, 1.02]) {
        const drawing = draw(restOf, part);
        const dots = ways(drawing).filter((way) => extent(way) < 1);
        const known = ways(resting(part < 0.5 ? one : two)).filter((way) => extent(way) < 1);
        expect(dots.length, `${one} to ${two} at ${part}`).toBe(known.length);
      }
    }
  });

  it("comes to rest from where it was while it turns into another one", () => {
    const moving = pose("show", [{ take: "play", time: 440 }]);
    const from = (part: number) => settle(moving, restOf("show"), part);
    expect(apart(from(0) as unknown as Drawing, moving)).toBeLessThan(0.1);
    expect(apart(from(1) as unknown as Drawing, resting("show"))).toBeLessThan(0.1);
    const draw = morph("show", "hide")!;
    expect(
      jump(
        moving,
        draw((name) => (name === "show" ? from(0) : restOf(name)), 0),
      ),
    ).toBeLessThan(0.1);
  });

  it("does not turn into something unrelated", () => expect(morph("bin", "sun")).toBeUndefined());
});
