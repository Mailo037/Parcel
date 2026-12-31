/** Times are in milliseconds. */
export interface Spring {
  /** How long one swing back and forth takes. Heavy things swing slowly. */
  beat: number;
  /** How fast it comes to rest: 1 never swings over the goal, 0.2 swings for long. */
  calm: number;
}

/** The springs of Parcel. Every movement of an icon hangs on one of them. */
export const SPRINGS = {
  /** Small, light parts that react at once. */
  crisp: { beat: 260, calm: 0.62 },
  /** Lids, sheets, arrows: one clear swing over the goal. */
  bouncy: { beat: 330, calm: 0.4 },
  /** What hangs freely: a bell, a clip. */
  loose: { beat: 420, calm: 0.17 },
  /** Bodies with weight. */
  heavy: { beat: 460, calm: 0.62 },
  /** Lines that are drawn. No swing. */
  even: { beat: 420, calm: 1 },
} as const satisfies Record<string, Spring>;

export type SpringName = keyof typeof SPRINGS;

/** Where a spring is that was asked at time 0 to go from 0 to 1. */
export function swing({ beat, calm }: Spring, time: number): number {
  if (time <= 0) return 0;
  const speed = ((2 * Math.PI) / beat) * time;
  if (calm >= 1) return 1 - Math.exp(-speed) * (1 + speed);
  const slow = Math.sqrt(1 - calm * calm);
  return 1 - Math.exp(-calm * speed) * (Math.cos(slow * speed) + (calm / slow) * Math.sin(slow * speed));
}

/** When the rest of a movement is too small to see. A whole turn takes longer to get there than a little shake. */
export function restAfter({ beat, calm }: Spring, by = 1): number {
  const speed = (2 * Math.PI) / beat;
  const small = Math.log(Math.max(100, Math.abs(by) * 4));
  return calm >= 1 ? (small + 2) / speed : small / (calm * speed);
}

/** One thing about an icon that changes over time, such as the angle of a lid. */
export interface Channel {
  value(time: number): number;
  /** When it rests. */
  end: number;
  /** Two runs that overlap are added up, as with a real spring that is pushed twice. What is drawn or gone once is not. */
  adds: boolean;
}

/**
 * A spring that gets new goals. It starts at 0, and a new goal finds it with the speed that it has at that moment.
 * For a spring this is simply the sum of all its answers.
 */
export function goals(name: SpringName | Spring, ...steps: (readonly [at: number, goal: number])[]): Channel {
  const spring = typeof name === "string" ? SPRINGS[name] : name;
  const changes = steps.map(([at, goal], i) => [at, goal - (steps[i - 1]?.[1] ?? 0)] as const);
  return {
    value: (time) => changes.reduce((sum, [at, by]) => sum + by * swing(spring, time - at), 0),
    end: Math.max(...changes.map(([at, by]) => at + restAfter(spring, by))),
    adds: true,
  };
}

/** For a spring that ends at 1 and tells how much of something is there. Pushed twice, there is still only one of it. */
export const once = (channel: Channel): Channel => ({ ...channel, adds: false });

/** Ways to go from 0 to 1 once, for things that come and go. None of them is even. */
export const PACE = {
  /** Falls: slow at first, then faster and faster. */
  fall: (t: number) => t * t,
  /** Is thrown and gets slower. */
  thrown: (t: number) => 1 - (1 - t) ** 3,
  /** Starts gently and ends gently. */
  gentle: (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2),
} as const;

/** Something that goes its way once, from 0 at `from` to 1 at `to`. Before and after it stands still. */
export function way(pace: keyof typeof PACE, from: number, to: number): Channel {
  return { value: (time) => PACE[pace](Math.min(1, Math.max(0, (time - from) / (to - from)))), end: to, adds: false };
}
