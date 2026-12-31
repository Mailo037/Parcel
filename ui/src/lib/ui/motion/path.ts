/**
 * The drawing of an icon as points, so that its parts can move. The points move, the line is drawn along them afterwards.
 * That way a line keeps its thickness, whatever happens to its shape.
 */
export interface Stroke {
  /** The start, and then three points for each curve: x, y, x, y, … */
  readonly at: readonly number[];
  readonly closed: boolean;
}

export type Point = readonly [x: number, y: number];

export const NOTHING: Stroke = { at: [], closed: false };

const NUMBERS: Record<string, number> = { M: 2, L: 2, H: 1, V: 1, C: 6, S: 4, A: 7, Z: 0 };

/** Reads the `d` of a path. Each part that starts with "M" becomes one stroke, everything in it becomes curves. The "e" in 1e-7 is no command. */
export function read(d: string): Stroke[] {
  const strokes: Stroke[] = [];
  let at: number[] = [];
  let [x, y, bx, by] = [0, 0, 0, 0];
  const end = (closed: boolean) => {
    if (at.length > 0) strokes.push({ at, closed });
    at = [];
  };
  const curve = (...points: number[]) => {
    if (at.length === 0) at.push(x, y);
    at.push(...points);
    [bx, by, x, y] = points.slice(2) as [number, number, number, number];
  };
  const straight = (toX: number, toY: number) =>
    curve(x + (toX - x) / 3, y + (toY - y) / 3, x + ((toX - x) * 2) / 3, y + ((toY - y) * 2) / 3, toX, toY);
  let [startX, startY] = [0, 0];

  for (const [, letter = "", rest = ""] of d.matchAll(/([a-df-z])([^a-df-z]*)/gi)) {
    const kind = letter.toUpperCase();
    const own = letter !== kind;
    const need = NUMBERS[kind];
    if (need === undefined) throw new Error(`"${letter}" is not known in ${d}`);
    if (kind === "Z") {
      if (Math.hypot(startX - x, startY - y) > 1e-6) straight(startX, startY);
      end(true);
      [x, y] = [startX, startY];
      continue;
    }
    const values = numbers(rest, kind === "A");
    if (values.length === 0 || values.length % need !== 0) throw new Error(`"${letter}${rest}" is not complete in ${d}`);
    for (let i = 0; i < values.length; i += need) {
      const v = values.slice(i, i + need).map((n, k) => {
        if (!own) return n;
        if (kind === "V") return n + y;
        if (kind === "H") return n + x;
        if (kind === "A") return k === 5 ? n + x : k === 6 ? n + y : n;
        return n + (k % 2 ? y : x);
      }) as [number, number, number, number, number, number, number];
      if (kind === "M" && i === 0) {
        end(false);
        [x, y] = [v[0], v[1]];
        [startX, startY] = [x, y];
      } else if (kind === "M" || kind === "L") straight(v[0], v[1]);
      else if (kind === "H") straight(v[0], y);
      else if (kind === "V") straight(x, v[0]);
      else if (kind === "C") curve(v[0], v[1], v[2], v[3], v[4], v[5]);
      else if (kind === "S") {
        const smooth = at.length > 2;
        curve(smooth ? 2 * x - bx : x, smooth ? 2 * y - by : y, v[0], v[1], v[2], v[3]);
      } else for (const part of arc([x, y], v)) curve(...part);
    }
  }
  end(false);
  return strokes;
}

/** In an arc the two flags may stand right next to the number that follows: `0 011 2`. */
function numbers(text: string, arc: boolean): number[] {
  const found: number[] = [];
  const number = /\s*,?\s*(-?(?:\d+\.?\d*|\.\d+)(?:e-?\d+)?)/iy;
  const flag = /\s*,?\s*([01])/y;
  let at = 0;
  for (;;) {
    const next = arc && [3, 4].includes(found.length % 7) ? flag : number;
    next.lastIndex = at;
    const hit = next.exec(text);
    if (!hit) return found;
    found.push(Number(hit[1]));
    at = next.lastIndex;
  }
}

/** An arc of an ellipse as curves of a quarter turn at most. See the appendix on arcs in the SVG standard. */
function arc(
  [x1, y1]: Point,
  [rx, ry, degrees, large, sweep, x2, y2]: [number, number, number, number, number, number, number],
): number[][] {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  const [hx, hy] = [(x1 - x2) / 2, (y1 - y2) / 2];
  const [px, py] = [cos * hx + sin * hy, cos * hy - sin * hx];
  if (rx === 0 || ry === 0 || (px === 0 && py === 0)) return [];
  const short = Math.max(1, Math.sqrt((px / rx) ** 2 + (py / ry) ** 2));
  const [a, b] = [Math.abs(rx) * short, Math.abs(ry) * short];
  const free = Math.max(0, (a * a * b * b - a * a * py * py - b * b * px * px) / (a * a * py * py + b * b * px * px));
  const side = (large === sweep ? -1 : 1) * Math.sqrt(free);
  const [cx, cy] = [(side * a * py) / b, (-side * b * px) / a];
  const from = Math.atan2((py - cy) / b, (px - cx) / a);
  let turn = Math.atan2((-py - cy) / b, (-px - cx) / a) - from;
  if (sweep === 1 && turn < 0) turn += 2 * Math.PI;
  if (sweep === 0 && turn > 0) turn -= 2 * Math.PI;

  const count = Math.ceil(Math.abs(turn) / (Math.PI / 2) - 1e-9);
  const step = turn / count;
  const pull = (4 / 3) * Math.tan(step / 4);
  const place = (u: number, v: number) => [
    cos * a * u - sin * b * v + cos * cx - sin * cy + (x1 + x2) / 2,
    sin * a * u + cos * b * v + sin * cx + cos * cy + (y1 + y2) / 2,
  ];
  return Array.from({ length: count }, (_, i) => {
    const [p, q] = [from + i * step, from + (i + 1) * step];
    return [
      ...place(Math.cos(p) - pull * Math.sin(p), Math.sin(p) + pull * Math.cos(p)),
      ...place(Math.cos(q) + pull * Math.sin(q), Math.sin(q) - pull * Math.cos(q)),
      ...(i === count - 1 ? [x2, y2] : place(Math.cos(q), Math.sin(q))),
    ];
  });
}

const short = (n: number) => String(Math.round(n * 1000) / 1000);

/** Writes strokes as the `d` of one path. */
export function write(strokes: readonly Stroke[]): string {
  let d = "";
  for (const { at, closed } of strokes) {
    if (at.length === 0) continue;
    d += `M${short(at[0]!)} ${short(at[1]!)}`;
    if (at.length > 2) d += `C${at.slice(2).map(short).join(" ")}`;
    if (closed) d += "Z";
  }
  return d;
}

/** Bends a stroke: every point goes where `to` sends it. All other movements are made of this. */
export function bend(stroke: Stroke, to: (x: number, y: number) => Point): Stroke {
  const at: number[] = [];
  for (let i = 0; i < stroke.at.length; i += 2) at.push(...to(stroke.at[i]!, stroke.at[i + 1]!));
  return { at, closed: stroke.closed };
}

export const move = (stroke: Stroke, dx: number, dy: number): Stroke => bend(stroke, (x, y) => [x + dx, y + dy]);

/** Turns clockwise around a point. */
export function turn(stroke: Stroke, degrees: number, [cx, cy]: Point): Stroke {
  const [sin, cos] = [Math.sin((degrees * Math.PI) / 180), Math.cos((degrees * Math.PI) / 180)];
  return bend(stroke, (x, y) => [cx + (x - cx) * cos - (y - cy) * sin, cy + (x - cx) * sin + (y - cy) * cos]);
}

/** Changes the size, seen from a point. At 0 nothing is left. */
export function size(stroke: Stroke, by: number | Point, [cx, cy]: Point): Stroke {
  const [kx, ky] = typeof by === "number" ? [by, by] : by;
  return Math.abs(kx) < 0.02 && Math.abs(ky) < 0.02 ? NOTHING : bend(stroke, (x, y) => [cx + (x - cx) * kx, cy + (y - cy) * ky]);
}

/** Something between two strokes of the same build: 0 is the first, 1 the second. Springs may go a little further. */
export function mix(from: Stroke, to: Stroke, part: number): Stroke {
  if (from.at.length !== to.at.length) throw new Error("Only strokes with the same number of points can turn into each other");
  return { at: from.at.map((n, i) => n + (to.at[i]! - n) * part), closed: part < 0.5 ? from.closed : to.closed };
}

/** How long each curve of a stroke is, measured with a few straight steps. */
function lengths({ at }: Stroke): number[] {
  const found: number[] = [];
  for (let i = 0; i + 7 < at.length; i += 6) {
    let [length, px, py] = [0, at[i]!, at[i + 1]!];
    for (let step = 1; step <= 8; step++) {
      const [x, y] = spot(at, i, step / 8);
      length += Math.hypot(x - px, y - py);
      [px, py] = [x, y];
    }
    found.push(length);
  }
  return found;
}

function spot(at: readonly number[], i: number, t: number): Point {
  const [a, b, c, d] = [(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t * t, t ** 3];
  return [a * at[i]! + b * at[i + 2]! + c * at[i + 4]! + d * at[i + 6]!, a * at[i + 1]! + b * at[i + 3]! + c * at[i + 5]! + d * at[i + 7]!];
}

/** The part of one curve between two times of it, as its eight numbers. */
function piece(at: readonly number[], i: number, from: number, to: number): number[] {
  const blossom = (r: number, s: number, t: number, axis: 0 | 1) => {
    const p = [0, 2, 4, 6].map((k) => at[i + k + axis]!);
    for (const [n, u] of [r, s, t].entries()) for (let k = 0; k < 3 - n; k++) p[k] = p[k]! + (p[k + 1]! - p[k]!) * u;
    return p[0]!;
  };
  return [
    [from, from, from],
    [from, from, to],
    [from, to, to],
    [to, to, to],
  ].flatMap(([r, s, t]) => [blossom(r!, s!, t!, 0), blossom(r!, s!, t!, 1)]);
}

/** Only the way from one part of a stroke to another, both between 0 and 1. A closed one may go on past its start, up to 2. */
export function cut(stroke: Stroke, from: number, to: number): Stroke {
  const round = stroke.closed && to > 1;
  const [a, b] = [Math.max(0, from), Math.min(round ? 2 : 1, to)];
  if (b - a < 0.004) return NOTHING;
  if (b - a >= 1) return stroke;
  const each = lengths(stroke);
  const all = each.reduce((sum, n) => sum + n, 0);
  const at: number[] = [];
  const add = (first: number, last: number) => {
    let done = 0;
    for (const [n, length] of each.entries()) {
      const [p, q] = [(first * all - done) / length, (last * all - done) / length];
      done += length;
      if (q <= 1e-6 || p >= 1 - 1e-6) continue;
      const part = piece(stroke.at, n * 6, Math.max(0, p), Math.min(1, q));
      at.push(...(at.length === 0 ? part : part.slice(2)));
    }
  };
  if (a >= 1) add(a - 1, b - 1);
  else {
    add(a, Math.min(1, b));
    if (b > 1) add(0, b - 1);
  }
  return { at, closed: false };
}

/** A straight line. */
export const line = (x1: number, y1: number, x2: number, y2: number): Stroke => read(`M${x1} ${y1}L${x2} ${y2}`)[0]!;

/** A round spot. */
export function spotAt(x: number, y: number, r: number): Stroke {
  if (r < 0.05) return NOTHING;
  return read(`M${x} ${y - r}a${r} ${r} 0 1 1 0 ${2 * r} ${r} ${r} 0 0 1 0 ${-2 * r}z`)[0]!;
}

/** Splits every curve into smaller ones, for strokes that are bent strongly. */
export function finer(stroke: Stroke, parts: number): Stroke {
  const at = stroke.at.slice(0, 2);
  for (let i = 0; i + 7 < stroke.at.length; i += 6)
    for (let n = 0; n < parts; n++) at.push(...piece(stroke.at, i, n / parts, (n + 1) / parts).slice(2));
  return { at, closed: stroke.closed };
}

/** The point after a part of the whole length. */
export function pointAt(stroke: Stroke, part: number): Point {
  const way = part <= 0.004 ? stroke.at : cut(stroke, 0, part).at.slice(-2);
  return [way[0]!, way[1]!];
}
