/**
 * How each icon moves. An icon is a small thing with parts: a lid with a hinge, a bell with a clapper, a paper plane.
 * The parts move as they would in real life, and at the end everything is where it was.
 *
 * - Before something goes one way, it often goes a little the other way.
 * - Parts that hang on others follow a little later.
 * - Nothing is stretched as a picture. Lines get longer, open, turn or are drawn, and keep their thickness.
 *
 * docs/ICONS.md explains how to add one.
 */
import type { IconName } from "../icons";
import { bend, cut, finer, line, mix, move, NOTHING, pointAt, read, size, spotAt, turn, type Point, type Stroke } from "./path";
import { goals, once, way, type Channel } from "./spring";

type Parts = readonly [Stroke, Stroke, Stroke, Stroke, Stroke, Stroke, Stroke, Stroke, Stroke, Stroke];

/** The parts of an icon in the order in which they stand in icons.ts. `l` is drawn as a line, `f` is solid. */
export interface Rest {
  l: Parts;
  f: Parts;
}

export interface Drawing {
  l: Stroke[];
  f: Stroke[];
}

export interface Motion<K extends string = string> {
  /** When somebody points at the icon or presses it. */
  play: Record<K, Channel>;
  /** For icons that can be on: when they are switched on and off. */
  on?: Partial<Record<K, Channel>>;
  off?: Partial<Record<K, Channel>>;
  /** For icons that report something: they play as soon as they show up, from this time on. */
  enter?: number;
  draw(rest: Rest, now: Record<K, number>, on: number): Drawing;
}

/** Only for the types: the channels in `play` are the numbers that `draw` gets. */
const motion = <K extends string>(it: {
  play: Record<K, Channel>;
  on?: Partial<Record<NoInfer<K>, Channel>>;
  off?: Partial<Record<NoInfer<K>, Channel>>;
  enter?: number;
  draw(rest: Rest, now: Record<NoInfer<K>, number>, on: number): Drawing;
}): Motion => it as Motion;

const MIDDLE: Point = [12, 12];
const STILL = goals("crisp");
const clamp = (n: number, low = 0, high = 1) => Math.min(high, Math.max(low, n));
/** 0 at both ends and 1 in the middle, for things that show up on the way. */
const hill = (t: number) => Math.sin(Math.PI * clamp(t));
/** The size of something that falls in from outside: it is there soon, but not at once. */
const arriving = (fallen: number) => clamp(2.4 * Math.sqrt(fallen));
/** What falls shut hits something and jumps back instead of going through it. */
const shut = Math.abs;

/** An arrow head made of two lines. The point shoots forward, and its arms are pressed back like wings. They never change their length. */
const chevron = (to: Point) =>
  motion({
    play: { tip: goals("bouncy", [0, -1], [90, 2.8], [230, 0]), fold: goals("bouncy", [30, -4], [110, 9], [250, 0]) },
    draw: ({ l: [head] }, { tip, fold }) => {
      const point: Point = [head.at[6]!, head.at[7]!];
      const wing = (side: 1 | -1) => turn(head, -side * fold, point).at;
      const at = head.at.flatMap((_, i) => {
        if (i % 2) return [];
        const side = (head.at[i]! - point[0]) * to[1] - (head.at[i + 1]! - point[1]) * to[0] < 0 ? -1 : 1;
        return wing(side).slice(i, i + 2);
      });
      return { l: [move({ at, closed: false }, tip * to[0], tip * to[1])], f: [] };
    },
  });

/** The head of an arrow with a shaft. `deep` is how far the ends of the head lie behind its point. */
function arrowHead(head: Stroke, [dx, dy]: Point, deep: number, tip: number, ends: number): Stroke {
  const front = Math.max(...pairs(head).map(([x, y]) => x * dx + y * dy));
  return bend(head, (x, y) => {
    const by = ends + (tip - ends) * (1 - (front - x * dx - y * dy) / deep);
    return [x + by * dx, y + by * dy];
  });
}

const pairs = ({ at }: Stroke): Point[] => Array.from({ length: at.length / 2 }, (_, i) => [at[2 * i]!, at[2 * i + 1]!]);

/** The bent arrow of an answer. The head pulls, the tail is dragged along. `way` is -1 to the left and 1 to the right. */
const answer = (side: 1 | -1) =>
  motion({
    play: {
      head: goals("bouncy", [0, -1.6], [110, 3.6], [280, 0]),
      tail: goals("heavy", [70, 0.5], [270, 0]),
      nod: goals("bouncy", [0, 5], [110, -9], [260, 0]),
    },
    draw: ({ l: [tail], f: [head] }, { head: pull, tail: short, nod }) => {
      const base = 12 + side * 2.5;
      return {
        l: [bend(cut(tail, 0, 1 - clamp(short, 0, 0.7)), (x, y) => [x + side * pull * (1 - clamp(Math.abs(x - base) / 10)), y])],
        f: [turn(move(head, side * pull, 0), side * nod, [base + side * pull, 11.2])],
      };
    },
  });

const STAR: Point = [12, 12.9];
const letter = read("M9.4 -2.6h5.2a1.1 1.1 0 0 1 1.1 1.1v3a1.1 1.1 0 0 1-1.1 1.1h-5.2a1.1 1.1 0 0 1-1.1-1.1v-3a1.1 1.1 0 0 1 1.1-1.1z")[0]!;
const spark = read("M12.8 -0.6v2a.8.8 0 0 1-1.6 0v-2a.8.8 0 0 1 1.6 0z")[0]!;
const WIND = [line(8, 16, 3, 21), line(4.6, 13.8, 1.4, 17)] as const;
const squiggle = read("M4.7 19.4c.9-1.9 2-2.1 2.2-.8s.9 1.6 1.7 0 1.9-2 2.1-.7.8 1.7 2.2 1.2")[0]!;
const rings = [read("M4.1 3.4A10.4 10.4 0 0 0 1.4 9")[0]!, read("M19.9 3.4a10.4 10.4 0 0 1 2.7 5.6")[0]!];
const glint = read("M7.2 11.4a3.7 3.7 0 0 1 3.7-4.1")[0]!;
const sheet = read("M8.4 14.2V9.6a1.2 1.2 0 0 1 1.2-1.2h4.8a1.2 1.2 0 0 1 1.2 1.2v4.6")[0]!;

/** The corners of a window in the order in which its line passes them. */
const CORNERS = [
  [1, -1],
  [1, 1],
  [-1, 1],
  [-1, -1],
] as const;
/** Where the middle of the upper edge of the tray lies on its line. */
const TRAY_TOP = 0.2572;
/** One of the two curved lines of the globe. The other one is its mirror image. */
const meridian = read("M12 4.3a7.7 7.7 0 0 1 0 15.4")[0]!;
/** How far around the globe these lines stand, in degrees. */
const REST_LINE = (Math.asin(3.3 / 7.7) * 180) / Math.PI;
/** All lines of the globe. Those at the sides lie on its rim while it rests. */
const LINES = [-90, -REST_LINE, REST_LINE, 90, 180 - REST_LINE, 180 + REST_LINE];
/** Which ray of the sun comes when, counted clockwise from the top. In icons.ts the straight ones stand first. */
const CLOCKWISE = [0, 4, 6, 2, 7, 3, 1, 5];
const RAYS = ["ray0", "ray1", "ray2", "ray3", "ray4", "ray5", "ray6", "ray7"] as const;
const rays = Object.fromEntries(RAYS.map((ray, n) => [ray, goals("bouncy", [n * 12, -1], [170 + n * 32, 0])])) as Record<
  (typeof RAYS)[number],
  Channel
>;

/** A line that gets longer or shorter at its end. */
const stretched = (it: Stroke, by: number): Stroke => (by < 0.06 ? NOTHING : size(it, [by, 1], [it.at[0]!, it.at[1]!]));

/** A line that runs out at its end and is drawn again from its start. Drawn a little too far, its last piece gets longer. */
function again(it: Stroke, gone: number, drawn: number): Stroke {
  if (gone < 1) return cut(it, gone, 1);
  if (drawn < 1) return cut(it, 0, drawn);
  const [px, py, , , , , x, y] = it.at.slice(-8) as [number, number, number, number, number, number, number, number];
  const last = it.at.length - 8;
  return {
    ...it,
    at: it.at.map((n, i) => (i <= last + 1 ? n : n + (i % 2 ? y - py : x - px) * 1.4 * (drawn - 1) * (Math.floor((i - last) / 2) / 3))),
  };
}

/** The corner of a sheet, folded over its slanted edge. 0 is folded, 0.5 stands up, 1 lies flat. */
const folded = (x: number, y: number, open: number): Point => {
  const off = x - 13.5 - (y - 4);
  return [x - open * off, y + open * off];
};

/** Farther from the middle or closer to it, counted from a circle around it. */
function outward(x: number, y: number, from: number, by: number): Point {
  const far = Math.hypot(x - 12, y - 12);
  const to = (from + (far - from) * by) / far;
  return [12 + (x - 12) * to, 12 + (y - 12) * to];
}

/** The quarter of an hour on the clock with its two hands turned. The corners keep their shape. */
const pie = (quarter: Stroke, start: number, end: number): Stroke =>
  bend(finer(quarter, 6), (x, y) => {
    const far = Math.hypot(x - 12, y - 12);
    const angle = (Math.atan2(x - 12, 12 - y) * 180) / Math.PI;
    const turned = ((angle + start + (end - start) * clamp((angle - 8) / 74)) * Math.PI) / 180;
    return [12 + far * Math.sin(turned), 12 - far * Math.cos(turned)];
  });

/** The front of a box or an envelope opens like a flap: it turns around its upper edge, seen from the front. */
const flap = (it: Stroke, hinge: number, open: number): Stroke =>
  bend(it, (x, y) => [x, y > hinge ? hinge + (y - hinge) * (1 - 2 * open) : y]);

/** Lids of an eye. 1 is open, -0.3 closed: both lie on one line then. */
const lids = (eye: Stroke, open: number): Stroke =>
  bend(eye, (x, y) => [x, 12 + (y - 12) * (y < 12 ? open : Math.max(0.3, 1 - (1 - open) * 0.54))]);

const eyeOf = (eye: Stroke, pupil: Stroke, open: number, look = 0): [Stroke, Stroke] => {
  const seen = clamp((open + 0.3) / 1.3);
  return [lids(eye, open), move(size(pupil, [1, seen], MIDDLE), look, (1 - seen) * 1.7)];
};

export const MOTIONS: Readonly<Record<IconName, Motion>> = {
  // The tray opens at the top, a letter falls in, the tray gives way a little and closes.
  inbox: motion({
    play: {
      mouth: goals("bouncy", [0, 6.4], [300, 0]),
      letter: way("fall", 50, 330),
      dip: goals("bouncy", [0, -0.9], [300, 2], [400, 0]),
    },
    draw: ({ l: [tray], f: [front] }, { mouth, letter: fallen, dip }) => {
      const wide = clamp(mouth, 0, 7);
      const open = wide < 0.3 ? tray : cut(tray, TRAY_TOP + wide / 107, 1 + TRAY_TOP - wide / 107);
      const lips = bend(open, (x, y) => [x, y < 5.05 ? y - (wide / 6.4) * 1.9 * clamp(1 - Math.abs(x - 12) / 3.6) : y]);
      const flying = fallen > 0 && fallen < 1;
      return {
        l: [move(lips, 0, dip)],
        f: [move(front, 0, dip), flying ? move(size(letter, arriving(fallen), [12, 0]), 0, -3 + fallen * 17.6) : NOTHING],
      };
    },
  }),

  // Pointing at it makes it rock. Switched on, it fills from the middle, turns by one point and throws sparks.
  star: motion({
    play: { turn: goals("bouncy", [0, -16], [120, 14], [260, 0]), sparks: STILL },
    on: { turn: goals("bouncy", [0, -22], [110, 72]), sparks: way("thrown", 150, 620) },
    off: { turn: goals("bouncy", [0, 14], [130, 0]) },
    draw: ({ l: [star] }, { turn: by, sparks }, on) => ({
      l: [turn(star, by, STAR)],
      f: [
        turn(size(star, clamp(on), STAR), by, STAR),
        ...[0, 1, 2, 3, 4].map((n) => turn(move(size(spark, 1.15 * hill(sparks), [12, 0]), 0, -3.6 * sparks), 36 + n * 72, STAR)),
      ],
    }),
  }),

  // One hand runs ahead, the other catches up, so the hour fills and empties again.
  clock: motion({
    play: { first: goals({ beat: 560, calm: 0.62 }, [0, -24], [120, 360]), second: goals({ beat: 760, calm: 0.62 }, [0, -14], [190, 360]) },
    draw: ({ l: [face], f: [hour] }, { first, second }) => ({ l: [face], f: [pie(hour, second, first)] }),
  }),

  // The sheet is turned over the rings, and the next day is marked.
  planned: motion({
    play: {
      page: way("gentle", 40, 380),
      left: goals("bouncy", [180, -1.7], [300, 0]),
      right: goals("bouncy", [230, -1.7], [350, 0]),
      mark: goals("bouncy", [0, -1], [330, 0]),
    },
    draw: ({ l: [frame, left, right, mark], f: [head] }, now) => {
      const y = 20 - now.page * 11;
      const curl = 2.6 * hill(now.page);
      // Near the lower edge it is as wide as the frame, whose corners are round there.
      const side = 6.5 - Math.sqrt(6.25 - Math.max(0, y - 17.5) ** 2);
      const turning = now.page > 0 && now.page < 1;
      return {
        l: [
          frame,
          move(left, 0, now.left),
          move(right, 0, now.right),
          stretched(mark, 1 + now.mark),
          turning ? read(`M${side} ${y}C8 ${y - curl} 16 ${y - curl} ${24 - side} ${y}`)[0]! : NOTHING,
        ],
        f: [head],
      };
    },
  }),

  // Backs up, darts away and leaves two lines of wind behind it.
  send: motion({
    play: {
      fly: goals("bouncy", [0, -1.6], [130, 3.4], [330, 0]),
      nose: goals("bouncy", [0, 5], [130, -7], [330, 0]),
      one: way("thrown", 190, 560),
      two: way("thrown", 230, 620),
    },
    draw: ({ l: [plane], f: [wing] }, { fly, nose, one, two }) => {
      const flying = (it: Stroke) => move(turn(it, nose, MIDDLE), 0.71 * fly, -0.71 * fly);
      const wind = (it: Stroke, t: number) => cut(it, clamp(t * 2 - 1), clamp(t * 2));
      return { l: [flying(plane), wind(WIND[0], one), wind(WIND[1], two)], f: [flying(wing)] };
    },
  }),

  // The corner is lifted, and the two lines are written again, one after the other.
  draft: motion({
    play: {
      corner: goals("bouncy", [0, 0.2], [230, 0]),
      gone: way("thrown", 0, 140),
      first: way("gentle", 140, 380),
      goneToo: way("thrown", 200, 330),
      second: way("gentle", 330, 540),
    },
    draw: ({ l: [page, first, second], f: [corner] }, now) => ({
      l: [page, again(first, now.gone, now.first), again(second, now.goneToo, now.second)],
      f: [bend(corner, (x, y) => folded(x, y, now.corner))],
    }),
  }),

  // The lid swings up like that of a chest, a sheet falls in, the lid falls shut and jumps once.
  archive: motion({
    play: {
      lid: goals("bouncy", [0, -2], [60, 34], [330, 0]),
      gone: way("thrown", 0, 90),
      sheet: way("fall", 110, 360),
      dip: goals("bouncy", [340, 1.6], [430, 0]),
    },
    draw: ({ l: [box, label], f: [lid] }, { lid: open, gone, sheet: fallen, dip }) => {
      const left = 1 - fallen;
      const paper = gone < 1 ? size(label, [1 - gone, 1], [12, 13]) : fallen < 1 ? NOTHING : label;
      // The sheet tips over while it falls, until it lies flat and is the label.
      const falling =
        fallen > 0 && fallen < 1
          ? move(
              turn(
                size(letter, [0.71 * arriving(fallen), (0.24 + 0.62 * Math.sqrt(left)) * arriving(fallen)], [12, 0]),
                -40 * left,
                [12, 0],
              ),
              -9.5 * left ** 1.5,
              13 - 14 * left,
            )
          : NOTHING;
      return { l: [move(box, 0, dip), move(paper, 0, dip)], f: [turn(move(lid, 0, dip), shut(open), [20, 9.2]), falling] };
    },
  }),

  // The lid opens, a ball of paper flies in, the can shakes and the lid falls shut.
  bin: motion({
    play: {
      lid: goals("bouncy", [0, -2], [60, 34], [380, 0]),
      ball: way("gentle", 40, 390),
      ribs: goals({ beat: 170, calm: 0.2 }, [340, 0.9], [400, 0]),
      dip: goals("bouncy", [350, 1.3], [440, 0]),
    },
    draw: ({ l: [can, left, right], f: [lid] }, { lid: open, ball, ribs, dip }) => {
      const x = -0.5 + 12 * ball;
      const y = 3.4 - 15.5 * ball * (1 - ball) * 1.35 + 11.4 * ball * ball;
      return {
        l: [move(can, 0, dip), move(left, ribs, dip), move(right, ribs, dip)],
        f: [
          turn(move(lid, 0, dip), shut(open), [18.6, 8]),
          ball > 0 && ball < 1 ? spotAt(x, y, 1.7 * clamp(ball * 6) * clamp((1 - ball) * 4)) : NOTHING,
        ],
      };
    },
  }),

  // The glass looks around once and catches the light.
  search: motion({
    play: {
      round: goals({ beat: 720, calm: 0.72 }, [0, -20], [90, 360]),
      tilt: goals("bouncy", [0, 9], [230, -7], [420, 0]),
      light: way("gentle", 160, 560),
    },
    draw: ({ l: [glass, handle] }, { round, tilt, light }) => {
      const angle = (round * Math.PI) / 180;
      const [dx, dy] = [2.1 * Math.sin(angle), 2.1 * (Math.cos(angle) - 1)];
      const place = (it: Stroke) => move(turn(it, tilt, [10.8, 10.8]), dx, dy);
      return { l: [place(glass), place(handle), cut(place(glint), clamp(light * 2 - 1), clamp(light * 2))], f: [] };
    },
  }),

  // Both arms make a quarter turn, one just ahead of the other.
  plus: motion({
    play: { first: goals("bouncy", [0, -12], [90, 90]), second: goals("bouncy", [10, -12], [100, 90]) },
    draw: ({ l: [up, across] }, { first, second }) => ({ l: [turn(up, first, MIDDLE), turn(across, second, MIDDLE)], f: [] }),
  }),

  // The panel slides almost shut and springs open again.
  side: motion({
    play: { edge: goals("bouncy", [0, 1.3], [100, -3], [270, 0]) },
    draw: ({ l: [frame], f: [panel] }, { edge }) => ({
      l: [frame],
      f: [bend(panel, (x, y) => [x > 6.5 ? 6.5 + ((x - 6.5) * (3.5 + clamp(edge, -3.2, 9))) / 3.5 : x, y])],
    }),
  }),

  menu: motion({
    play: { a: goals("bouncy", [0, -0.5], [150, 0]), b: goals("bouncy", [60, -0.5], [210, 0]), c: goals("bouncy", [120, 0.6], [270, 0]) },
    draw: ({ l: [a, b, c] }, now) => ({ l: [stretched(a, 1 + now.a), stretched(b, 1 + now.b), stretched(c, 1 + now.c)], f: [] }),
  }),

  down: chevron([0, 1]),
  up: chevron([0, -1]),
  left: chevron([-1, 0]),
  right: chevron([1, 0]),

  // Winds up and snaps round by a quarter turn, one arm just ahead of the other.
  x: motion({
    play: { first: goals("bouncy", [0, 12], [90, -90]), second: goals("bouncy", [10, 12], [100, -90]) },
    draw: ({ l: [a, b] }, { first, second }) => ({ l: [turn(a, first, MIDDLE), turn(b, second, MIDDLE)], f: [] }),
  }),

  // Drops to where the taskbar is and jumps back.
  min: motion({
    play: { drop: goals("bouncy", [0, -1.4], [90, 5], [240, 0]), short: goals("bouncy", [90, -0.45], [240, 0]) },
    draw: ({ l: [bar] }, { drop, short }) => ({ l: [move(size(bar, [1 + short, 1], MIDDLE), 0, drop)], f: [] }),
  }),
  // The four corners jump apart.
  max: motion({
    play: { out: goals("bouncy", [0, -0.6], [90, 1.6], [240, 0]) },
    draw: ({ l: [window] }, { out }) => ({
      l: CORNERS.map(([dx, dy], n) => move(cut(window, 0.0863 + n / 4, 0.3363 + n / 4), dx * out, dy * out)),
      f: [],
    }),
  }),
  restore: motion({
    play: { front: goals("bouncy", [0, -0.7], [100, 1.4], [240, 0]), back: goals("bouncy", [50, -0.7], [150, 1.4], [290, 0]) },
    draw: ({ l: [front, behind] }, now) => ({ l: [move(front, -now.front, now.front), move(behind, now.back, -now.back)], f: [] }),
  }),

  // The head pulls, the far end of the line follows.
  back: motion({
    play: {
      tip: goals("bouncy", [0, -1.4], [100, 3.4], [260, 0]),
      fins: goals("bouncy", [10, -1.4], [110, 3.3], [270, 0]),
      end: goals("bouncy", [50, -1], [130, 2.6], [290, 0]),
    },
    draw: ({ l: [shaft, head] }, { tip, fins, end }) => ({
      l: [bend(shaft, (x, y) => [x - tip - ((end - tip) * (x - 6)) / 13, y]), arrowHead(head, [-1, 0], 5.5, tip, fins)],
      f: [],
    }),
  }),
  reply: answer(-1),
  forward: answer(1),

  // Hangs on its upper bend, swings, and its wire slides a little.
  clip: motion({
    play: { swing: goals("loose", [0, 15], [130, -13], [270, 0]), wire: goals("bouncy", [0, 0.16], [260, 0]) },
    draw: ({ l: [wire] }, { swing, wire: slip }) => ({ l: [turn(cut(wire, 0, 1 - clamp(slip, 0, 0.3)), swing, [15.6, 6.6])], f: [] }),
  }),

  // A wave goes through the dots.
  more: motion({
    play: {
      a: goals("bouncy", [0, -3.8], [140, 0]),
      b: goals("bouncy", [80, -3.8], [220, 0]),
      c: goals("bouncy", [160, -3.8], [300, 0]),
    },
    draw: ({ f: [a, b, c] }, now) => ({ l: [], f: [move(a, 0, now.a), move(b, 0, now.b), move(c, 0, now.c)] }),
  }),

  // Runs out at its end and is drawn again with a flick.
  check: motion({
    play: { gone: way("thrown", 0, 170), drawn: once(goals("bouncy", [170, 1])) },
    enter: 170,
    draw: ({ l: [tick] }, { gone, drawn }) => ({ l: [again(tick, gone, drawn)], f: [] }),
  }),

  // Writes a few letters and springs back.
  pen: motion({
    play: {
      ink: way("gentle", 60, 520),
      dry: way("gentle", 330, 760),
      home: once(goals("bouncy", [540, 1])),
      wrist: goals({ beat: 420, calm: 0.3 }, [0, 7], [200, -7], [400, 5], [560, 0]),
    },
    draw: ({ l: [body], f: [cap] }, { ink, dry, home, wrist }) => {
      const [x, y] = pointAt(squiggle, ink);
      const by: Point = [(x - 4.7) * (1 - home), (y - 19.4) * (1 - home)];
      const hold = (it: Stroke) => move(turn(it, wrist, [4.8, 19.2]), ...by);
      return { l: [hold(body), ink > 0 && dry < 1 ? cut(squiggle, dry, ink) : NOTHING], f: [hold(cap)] };
    },
  }),

  // The copy slips under the sheet it came from, slides out again, and the sheet gives way a little.
  copy: motion({
    play: { front: goals("bouncy", [0, -1.8], [120, 1.9], [290, 0]), back: goals("bouncy", [130, -1.2], [290, 0]) },
    draw: ({ l: [behind, edge], f: [sheet] }, { front, back }) => ({
      l: [move(behind, back, back), move(edge, front, front)],
      f: [move(sheet, front, front)],
    }),
  }),

  // The flap flies open and falls shut again.
  mail: motion({
    play: { flap: goals("bouncy", [0, -0.06], [70, 1], [330, 0]), dip: goals("bouncy", [0, 1], [90, -1.2], [340, 0.9], [430, 0]) },
    draw: ({ l: [envelope], f: [front] }, { flap: open, dip }) => ({
      l: [move(envelope, 0, dip)],
      f: [move(flap(front, 6.7, shut(open)), 0, dip)],
    }),
  }),

  // Folds shut, flies open, and the sheet looks out for a moment.
  mailopen: motion({
    play: {
      roof: goals("bouncy", [0, 1.75], [190, 0]),
      sheet: goals("bouncy", [230, 0.66], [520, 0]),
      dip: goals("bouncy", [160, 1.1], [260, 0]),
    },
    draw: ({ l: [back], f: [pocket] }, { roof, sheet: up, dip }) => ({
      l: [
        move(
          bend(back, (x, y) => [x, y < 10.5 ? 10.5 + (y - 10.5) * (1 - roof) : y]),
          0,
          dip,
        ),
        // Folded shut, the edge where the flap is folded stays on top.
        roof > 1 ? line(4, 10.5 + dip, 20, 10.5 + dip) : NOTHING,
        up > 0.06 && roof < 0.6 ? bend(sheet, (x, y) => [x, Math.min(14.2, y + (1 - up) * 5.8) + dip]) : NOTHING,
      ],
      f: [move(pocket, 0, dip)],
    }),
  }),

  // Swings on its hook. The clapper is late, and the sound goes off to both sides.
  bell: motion({
    play: {
      swing: goals({ beat: 420, calm: 0.26 }, [0, -9], [140, 9], [330, 0]),
      clapper: goals({ beat: 420, calm: 0.26 }, [60, -14], [200, 14], [390, 0]),
      sound: way("thrown", 150, 700),
    },
    draw: ({ l: [bell], f: [clapper] }, { swing, clapper: late, sound }) => ({
      l: [turn(bell, swing, [12, 4]), ...rings.map((ring) => cut(ring, clamp(sound * 2 - 1), clamp(sound * 2)))],
      f: [turn(clapper, late, [12, 5])],
    }),
  }),

  // The bar is struck through once more.
  stop: motion({
    play: { gone: way("thrown", 0, 140), drawn: way("gentle", 140, 320), jolt: goals("bouncy", [230, 12], [320, 0]) },
    draw: ({ l: [ring, bar] }, { gone, drawn, jolt }) => ({ l: [ring, turn(again(bar, gone, drawn), jolt, MIDDLE)], f: [] }),
  }),

  // The arrow winds up, drops into the tray, and the tray gives way.
  download: motion({
    play: {
      head: goals("bouncy", [0, -2.4], [140, 3], [270, 0]),
      end: goals("bouncy", [50, -2.4], [200, 3], [330, 0]),
      tray: goals("bouncy", [215, 1.7], [310, 0]),
    },
    draw: ({ l: [tray, shaft], f: [head] }, now) => ({
      l: [move(tray, 0, now.tray), bend(shaft, (x, y) => [x, y + now.end + ((now.head - now.end) * (y - 4)) / 8])],
      f: [move(head, 0, now.head)],
    }),
  }),

  // The sun goes down behind the hills and comes up again.
  image: motion({
    play: { sun: goals("heavy", [0, -1], [70, 6.4], [330, 0]), hills: goals("bouncy", [170, -0.22], [330, 0.2], [430, 0]) },
    draw: ({ l: [frame], f: [hills, sun] }, now) => ({
      l: [frame],
      f: [bend(hills, (x, y) => [x, y < 16 ? 16 + (y - 16) * (1 + now.hills) : y]), move(sun, -0.15 * now.sun, now.sun)],
    }),
  }),

  // Both boxes take a breath.
  roomy: motion({
    play: { a: goals("bouncy", [0, 0.8], [100, -1.6], [240, 0]), b: goals("bouncy", [50, -0.8], [150, 1.6], [290, 0]) },
    draw: ({ l: [a, b] }, now) => ({ l: [move(a, 0, now.a), move(b, 0, now.b)], f: [] }),
  }),
  dense: motion({
    play: { a: goals("bouncy", [0, -0.3], [170, 0]), b: goals("bouncy", [50, -0.3], [220, 0]) },
    draw: ({ l: [a, b, c, d] }, now) => ({
      l: [move(a, 0, -6 * now.a), move(b, 0, -2 * now.b), move(c, 0, 2 * now.b), move(d, 0, 6 * now.a)],
      f: [],
    }),
  }),

  // The funnel turns upside down and back.
  filter: motion({
    play: {
      a: goals("bouncy", [0, -0.62], [190, 0]),
      b: goals("bouncy", [50, -0.3], [240, 0]),
      c: goals("bouncy", [90, 2.6], [290, 0]),
    },
    draw: ({ l: [a, b, c] }, now) => ({
      l: [size(a, [1 + now.a, 1], MIDDLE), size(b, [1 + now.b, 1], MIDDLE), size(c, [Math.max(0.2, 1 + now.c), 1], MIDDLE)],
      f: [],
    }),
  }),

  // One more letter lands on the pile, and what lay on top slides behind the envelope.
  all: motion({
    play: {
      slide: way("gentle", 0, 190),
      next: way("fall", 90, 260),
      pile: goals("bouncy", [0, -0.6], [190, 1.6], [290, 0]),
      flap: goals("bouncy", [190, 0.18], [310, 0]),
    },
    draw: ({ l: [front, second], f: [top] }, { slide, next, pile, flap: open }) => ({
      l: [
        move(front, 0, pile),
        move(second, 0, 3.5 * slide + pile * slide),
        next > 0 ? move(size(second, [arriving(next), 1], [12, 5]), 0, -5.5 * (1 - next) + 0.7 * pile * next) : NOTHING,
      ],
      f: [move(flap(top, 9.6, shut(open)), 0, pile)],
    }),
  }),

  // Winds up, makes half a turn and comes to rest between its teeth.
  gear: motion({
    play: { turn: goals({ beat: 760, calm: 0.5 }, [0, -16], [140, 180]), hub: goals("bouncy", [0, -0.3], [200, 0]) },
    draw: ({ l: [ring, cog], f: [hub] }, now) => ({ l: [ring, turn(cog, now.turn, MIDDLE)], f: [size(hub, 1 + now.hub, MIDDLE)] }),
  }),

  // Shakes its head.
  spam: motion({
    play: {
      shake: goals({ beat: 230, calm: 0.2 }, [0, -11], [80, 12], [190, 0]),
      mark: goals("bouncy", [40, -1.7], [190, 0]),
      dot: goals("bouncy", [90, -1.5], [220, 0]),
    },
    draw: ({ l: [sign, mark], f: [dot] }, { shake, mark: up, dot: late }) => ({
      l: [turn(sign, shake, MIDDLE), move(mark, 0, up)],
      f: [move(dot, 0, late)],
    }),
  }),

  // Pulls back, runs once around, and its tail catches up.
  refresh: motion({
    play: { turn: goals({ beat: 760, calm: 0.62 }, [0, -34], [140, 360]), tail: goals("heavy", [150, 0.5], [420, 0]) },
    draw: ({ l: [arc], f: [head] }, { turn: by, tail }) => ({
      l: [turn(cut(arc, clamp(tail, 0, 0.75), 1), by, MIDDLE)],
      f: [turn(head, by, MIDDLE)],
    }),
  }),

  // Really turns: the lines wander over the front, and those from the back follow.
  globe: motion({
    play: { turn: goals({ beat: 900, calm: 0.62 }, [0, -14], [130, 180]) },
    draw: ({ l: [rim, , middle] }, { turn: by }) => ({
      l: [
        rim,
        middle,
        ...LINES.map((at) => {
          const angle = ((at + by) * Math.PI) / 180;
          return Math.cos(angle) > 0 ? size(meridian, [Math.sin(angle), 1], MIDDLE) : NOTHING;
        }),
      ],
      f: [],
    }),
  }),

  // Pulls its rays in and sends them out again, one after the other.
  sun: motion({
    play: {
      turn: goals("heavy", [60, 45]),
      disc: goals("bouncy", [0, -0.2], [200, 0.12], [330, 0]),
      ...rays,
    },
    draw: ({ l: rays, f: [disc] }, now) => ({
      l: rays.slice(0, 8).map((ray, n) => {
        const long = 1 + now[RAYS[CLOCKWISE[n]!]!];
        return long < 0.12
          ? NOTHING
          : turn(
              bend(ray, (x, y) => outward(x, y, 6.8, long)),
              now.turn,
              MIDDLE,
            );
      }),
      f: [size(disc, 1 + now.disc, MIDDLE)],
    }),
  }),

  // Rocks in the sky, and two stars light up.
  moon: motion({
    play: {
      rock: goals({ beat: 560, calm: 0.32 }, [0, -16], [190, 12], [400, 0]),
      one: goals("bouncy", [90, 1], [430, 0]),
      two: goals("bouncy", [210, 1], [540, 0]),
    },
    draw: ({ l: [moon] }, { rock, one, two }) => ({
      l: [turn(moon, rock, MIDDLE)],
      f: [spotAt(16.4, 5.6, 1.25 * Math.max(0, one)), spotAt(19.6, 9.6, 0.95 * Math.max(0, two))],
    }),
  }),

  // The border between light and dark swings over the screen.
  screen: motion({
    play: { edge: goals("bouncy", [0, 4.4], [150, -4.6], [320, 0]) },
    draw: ({ l: [frame, foot], f: [half] }, { edge }) => ({
      l: [frame, foot],
      f: [bend(half, (x, y) => [x <= 18 ? 18 - ((18 - x) * (6 - clamp(edge, -6, 5.6))) / 6 : x, y])],
    }),
  }),

  // Shoots out of the box, and the box is pushed back.
  open: motion({
    play: {
      head: goals("bouncy", [0, -1.6], [120, 3], [270, 0]),
      end: goals("bouncy", [50, -1.6], [190, 2.2], [340, 0]),
      box: goals("bouncy", [120, 1], [220, 0]),
    },
    draw: ({ l: [box, shaft], f: [head] }, now) => ({
      l: [
        move(box, -now.box, now.box),
        bend(shaft, (x, y) => {
          const by = now.end + ((now.head - now.end) * (x - 12)) / 6;
          return [x + by, y - by];
        }),
      ],
      f: [move(head, now.head, -now.head)],
    }),
  }),

  // Looks to both sides and blinks.
  show: motion({
    play: { look: goals("heavy", [0, -2.5], [210, 2.5], [430, 0]), lid: goals("crisp", [380, -1.3], [490, 0]) },
    draw: ({ l: [eye], f: [pupil] }, { look, lid }) => {
      const [outline, ball] = eyeOf(eye, pupil, Math.max(-0.3, 1 + lid), look);
      return { l: [outline], f: [ball] };
    },
  }),
  hide: motion({
    play: { lid: goals("bouncy", [0, -0.55], [230, 0]), gone: way("thrown", 0, 150), drawn: once(goals("bouncy", [150, 1])) },
    draw: ({ l: [eye, bar] }, { lid, gone, drawn }) => ({ l: [lids(eye, 1 + lid), again(bar, gone, drawn)], f: [] }),
  }),

  // Trembles on its foot, and the mark jumps up.
  alert: motion({
    play: {
      shake: goals({ beat: 220, calm: 0.19 }, [0, -8], [80, 9], [180, 0]),
      mark: goals("bouncy", [30, -1.7], [190, 0]),
      dot: goals("bouncy", [80, -1.4], [220, 0]),
    },
    enter: 0,
    draw: ({ l: [sign, mark], f: [dot] }, { shake, mark: up, dot: late }) => ({
      l: [sign, move(mark, 0, up)].map((it) => turn(it, shake, [12, 18.8])),
      f: [turn(move(dot, 0, late), shake, [12, 18.8])],
    }),
  }),

  // The dot of the i hops, and the stem gives way under it as it lands.
  info: motion({
    play: {
      dot: goals("bouncy", [0, 0.6], [90, -2.6], [260, 0]),
      stem: goals("bouncy", [0, 0.4], [250, 0.7], [380, 0]),
    },
    draw: ({ l: [ring, stem], f: [dot] }, now) => ({ l: [ring, move(stem, 0, now.stem)], f: [move(dot, 0, now.dot)] }),
  }),
};

/** Two icons that turn into each other, and what lies between them: 0 is the first, 1 the second. */
interface Morph {
  from: IconName;
  to: IconName;
  draw(from: Rest, to: Rest, part: number): Drawing;
}

const MORPHS: Morph[] = [
  // The four lines are the upper and lower edges of the two boxes.
  {
    from: "dense",
    to: "roomy",
    draw: ({ l: lines }, _, part) => ({
      l: halves.map((half, n) =>
        bend(half, (x, y) => [x, EDGES[n]! + (y - EDGES[n]!) * part + (lines[n]!.at[1]! - EDGES[n]!) * (1 - part)]),
      ),
      f: [],
    }),
  },
  // The window gets smaller and shows the edge of a second one, which was behind it all the time.
  {
    from: "max",
    to: "restore",
    draw: ({ l: [window] }, { l: [front, behind] }, part) => ({
      l: [mix(window, front, part), behind],
      f: [],
    }),
  },
  // The eye squints for a moment while the bar goes through it.
  {
    from: "show",
    to: "hide",
    draw: ({ l: [open], f: [pupil] }, { l: [shut, bar] }, part) => {
      const [outline, ball] = eyeOf(mix(open, shut, clamp(part)), pupil, 1 - 0.75 * hill(part));
      // The spring swings a little past its goal and back. A bar as short as that would only be a dot beside the eye.
      return { l: [outline, part > 0.04 ? again(bar, 1, clamp(part, 0, 1.3)) : NOTHING], f: [size(ball, clamp(1 - 1.4 * part), MIDDLE)] };
    },
  },
];

/** The boxes of the roomy icon, cut into upper and lower halves, and where their edges lie. */
const halves = [
  "M5 7.5V6.5A1.5 1.5 0 0 1 6.5 5h11A1.5 1.5 0 0 1 19 6.5V7.5",
  "M5 7.5V8.5A1.5 1.5 0 0 0 6.5 10h11A1.5 1.5 0 0 0 19 8.5V7.5",
  "M5 16.5V15.5A1.5 1.5 0 0 1 6.5 14h11A1.5 1.5 0 0 1 19 15.5V16.5",
  "M5 16.5V17.5A1.5 1.5 0 0 0 6.5 19h11A1.5 1.5 0 0 0 19 17.5V16.5",
].map((d) => read(d)[0]!);
const EDGES = [5, 10, 14, 19];

/** Somebody pressed a button while its icon was moving: what moved comes to rest while the icon turns into the other one. */
export const settle = (moving: Drawing, rest: Rest, part: number): Rest => {
  const calm = (kind: "l" | "f") =>
    rest[kind].map((stroke, n) => {
      const last = moving[kind][n];
      return last?.at.length === stroke.at.length ? mix(last, stroke, clamp(part)) : stroke;
    }) as unknown as Parts;
  return { l: calm("l"), f: calm("f") };
};

/** How one icon turns into another, or nothing if the two have nothing in common. */
export function morph(from: IconName, to: IconName): ((rest: (name: IconName) => Rest, part: number) => Drawing) | undefined {
  const there = MORPHS.find((it) => it.from === from && it.to === to);
  if (there) return (rest, part) => there.draw(rest(from), rest(to), part);
  const back = MORPHS.find((it) => it.from === to && it.to === from);
  return back && ((rest, part) => back.draw(rest(to), rest(from), 1 - part));
}
