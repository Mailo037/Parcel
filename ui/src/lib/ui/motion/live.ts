import { DIRECTED, ICONS, type IconName } from "../icons";
import { MOTIONS, morph, settle, type Drawing, type Rest } from "./motions";
import { read, write } from "./path";
import { goals, type Channel } from "./spring";

/** What is written into the two paths of an icon. */
export interface Lines {
  l: string;
  f: string;
}

const rests = new Map<IconName, Rest>();

/** The parts of an icon at rest. They are read once, when an icon moves for the first time. */
export function restOf(name: IconName): Rest {
  let rest = rests.get(name);
  if (!rest) rests.set(name, (rest = { l: read(ICONS[name].l), f: read(ICONS[name].f) } as unknown as Rest));
  return rest;
}

/** An icon that stands still. Switched on, its line is filled. */
export const still = (name: IconName, on = false): Lines => ({
  l: ICONS[name].l,
  f: on && MOTIONS[name].on ? ICONS[name].l : ICONS[name].f,
});

type Take = "play" | "on" | "off";

const endOf = (channels: Partial<Record<string, Channel>>) => Math.max(0, ...Object.values(channels).map((channel) => channel?.end ?? 0));

/**
 * When an icon may be pushed again while it still moves. Pressing it again and again pushes its springs again, but not so often
 * that the lid flies off. What falls or is drawn once has to be there first.
 */
export function readyAfter(name: IconName): number {
  const { play } = MOTIONS[name];
  const once = Object.fromEntries(Object.entries(play).filter(([, channel]) => !channel.adds));
  return Math.max(endOf(once), Math.min(450, endOf(play) * 0.45));
}

/** How an icon looks a while after its movements began. Also used by the gallery and the tests. */
export function pose(name: IconName, runs: { take: Take; time: number }[], on = 0): Drawing {
  const motion = MOTIONS[name];
  const now: Record<string, number> = {};
  for (const key of Object.keys(motion.play)) {
    now[key] = 0;
    for (const { take, time } of runs) {
      const channel = motion[take]?.[key];
      if (channel) now[key] = channel.adds ? now[key]! + channel.value(time) : channel.value(time);
    }
  }
  return motion.draw(restOf(name), now, on);
}

/** Something between 0 and 1 that swings to its new place. */
class Level {
  #from: number;
  #goal: number;
  #pushes: { start: number; by: number }[] = [];

  constructor(at: number) {
    this.#from = this.#goal = at;
  }

  to(goal: number, now: number): void {
    if (goal !== this.#goal) this.#pushes.push({ start: now, by: goal - this.#goal });
    this.#goal = goal;
  }

  at(now: number): number {
    return this.#pushes.reduce((sum, { start, by }) => sum + by * TURN.value(now - start), this.#from);
  }

  resting(now: number): boolean {
    return this.#pushes.every(({ start }) => now - start >= TURN.end);
  }
}

/** From one icon to another, and from off to on. */
const TURN = goals({ beat: 340, calm: 0.55 }, [0, 1]);
/** Two icons that have nothing in common: one blurs out in this time, then the other one comes. */
const FADE = 110;
/** Whoever only passes by with the mouse does not set everything in motion. */
const PASSING = 40;
/** A finger that lands on a button and starts to scroll the page right away did not reach for it. */
const LANDING = 60;

/** The focus that comes this soon after a key was moved by it. */
const STEP = 100;

/** Whoever pressed the button of an icon within this time wanted what happens to it. */
const PRESSED = 700;

/** The clock of all icons. The gallery slows it down to look at details, and it goes on from where it is. */
const pace = { speed: 1, since: 0, from: 0 };
const clock = () => pace.from + (performance.now() - pace.since) * pace.speed;
export const time = {
  get speed() {
    return pace.speed;
  },
  set speed(speed) {
    Object.assign(pace, { from: clock(), since: performance.now(), speed });
  },
};

const calm = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : undefined;
const all = new WeakMap<Element, Live>();
const moving = new Set<Live>();
let ticking = 0;

function tick(): void {
  const now = clock();
  for (const icon of moving) {
    let more = false;
    try {
      more = icon.step(now);
    } catch (error) {
      // One broken drawing must not stop all the others.
      reportError(error);
    }
    if (!more) moving.delete(icon);
  }
  ticking = moving.size > 0 ? requestAnimationFrame(tick) : 0;
}

/** Keeps the two paths of one icon on the screen in motion. While it rests, it costs nothing. */
export class Live {
  readonly #svg: SVGSVGElement;
  /** What it should be, and what is drawn until it has changed. */
  #name: IconName;
  #shown: IconName;
  /** Undefined for icons that cannot be switched on. */
  #on: boolean | undefined;
  #filled: Level;
  #runs: { take: Take; start: number; end: number }[] = [];
  #morph: { from: IconName; to: IconName; draw: (now: number) => Drawing; part: Level } | undefined;
  #fade: Animation | undefined;
  #pressed = -Infinity;

  constructor(svg: SVGSVGElement, name: IconName, on: boolean | undefined) {
    this.#svg = svg;
    this.#name = this.#shown = name;
    this.#on = on;
    this.#filled = new Level(on ? 1 : 0);
    all.set(svg, this);
    listen();
    const enter = MOTIONS[name].enter;
    if (enter !== undefined && !isSign(svg) && !svg.closest("[inert]")) this.play("play", enter);
  }

  /** The icon gets another meaning. It never jumps, it turns into the new one. */
  become(name: IconName, on: boolean | undefined): void {
    if (name === this.#name && on === this.#on) return;
    const now = clock();
    const [before, switched] = [this.#name, this.#on !== undefined && on !== undefined && on !== this.#on];
    this.#name = name;
    this.#on = on;
    if (calm?.matches) {
      this.#filled = new Level(on ? 1 : 0);
      if (name !== before || MOTIONS[name].on) this.#blend();
      return;
    }
    if (name === before) {
      this.#filled.to(on ? 1 : 0, now);
      // Another mail with a star only fills the icon. The sparks are for the person who gives one.
      if (switched && this.#wanted()) this.play(on ? "on" : "off");
      return this.#go();
    }
    this.#filled = new Level(on ? 1 : 0);
    if (this.#fade) return;
    const known = this.#morph;
    if (known && (name === known.from || name === known.to)) known.part.to(name === known.to ? 1 : 0, now);
    else {
      const draw = known ? undefined : morph(before, name);
      this.#morph = undefined;
      if (!draw) return this.#blend();
      const part = new Level(0);
      part.to(1, now);
      const moved = this.#runs.length > 0 && this.#shown === before ? pose(before, this.#times(now)) : undefined;
      // What moved comes to rest once, also when the icon changes its mind and turns back.
      const from = (time: number) => (it: IconName) =>
        moved && it === before ? settle(moved, restOf(it), TURN.value(time - now)) : restOf(it);
      this.#morph = { from: before, to: name, draw: (time) => draw(from(time), part.at(time)), part };
    }
    this.#runs = [];
    this.#go();
  }

  /** The button of the icon was pressed. What can be switched on waits for the answer. */
  press(): void {
    this.#pressed = performance.now();
    if (this.#on === undefined || !MOTIONS[this.#shown].on) this.play();
  }

  #wanted(): boolean {
    return performance.now() - this.#pressed < PRESSED;
  }

  /** Starts a movement, `skip` milliseconds after its beginning. */
  play(take: Take = "play", skip = 0): void {
    if (calm?.matches || this.#morph || this.#fade) return;
    const now = clock();
    const last = this.#runs.at(-1);
    if (last && take === "play" && now - last.start < readyAfter(this.#shown)) return;
    this.#runs.push({ take, start: now - skip, end: now - skip + endOf(MOTIONS[this.#shown][take] ?? {}) });
    this.#go();
  }

  /** Draws one picture. False when nothing moves any more. */
  step(now: number): boolean {
    // They end together, because a run may rest somewhere else than it began, such as after a quarter turn.
    if (this.#runs.every(({ end }) => now >= end)) this.#runs = [];
    if (this.#morph) {
      const { draw, part } = this.#morph;
      if (!part.resting(now)) return this.#draw(draw(now));
      this.#morph = undefined;
      this.#shown = this.#name;
    } else if (this.#runs.length > 0 || !this.#filled.resting(now)) {
      return this.#draw(pose(this.#shown, this.#times(now), this.#filled.at(now)));
    }
    this.#rest();
    return false;
  }

  /** Moves what tells something, such as a warning. Its place has just been opened. */
  greet(): void {
    const enter = MOTIONS[this.#shown].enter;
    if (enter !== undefined) this.play("play", enter);
  }

  #times(now: number) {
    return this.#runs.map(({ take, start }) => ({ take, time: now - start }));
  }

  end(): void {
    moving.delete(this);
    this.#fade?.cancel();
  }

  #go(): void {
    this.step(clock());
    moving.add(this);
    ticking ||= requestAnimationFrame(tick);
  }

  #draw({ l, f }: Drawing): true {
    this.#write({ l: write(l), f: write(f) });
    return true;
  }

  #rest(): void {
    this.#write(still(this.#shown, this.#on));
  }

  #write({ l, f }: Lines): void {
    const [line, solid] = this.#svg.children;
    line?.setAttribute("d", l);
    solid?.setAttribute("d", f);
  }

  /** Blurs the old icon out and the new one in. With reduced motion it only fades. */
  #blend(): void {
    const gone = { opacity: 0, filter: calm?.matches ? "none" : "blur(4px)" };
    const change = () => {
      this.#fade = undefined;
      this.#runs = [];
      this.#morph = undefined;
      this.#shown = this.#name;
      this.#svg.toggleAttribute("data-flip", DIRECTED.has(this.#name));
      this.#rest();
    };
    if (this.#fade) return;
    if (!this.#svg.animate) return change();
    this.#fade = this.#svg.animate([{}, gone], { duration: FADE, easing: "ease-in", fill: "forwards" });
    this.#fade.onfinish = () => {
      const out = this.#fade;
      change();
      this.#svg.animate([gone, {}], { duration: FADE * 1.5, easing: "ease-out" });
      out?.cancel();
      if (this.#wanted()) this.play();
    };
  }
}

/** Small signs in a line of text, such as the star in a row of the list. They only tell something and keep still. */
const isSign = (svg: Element) => svg.closest(".ico") !== null;

const PRESSABLE = "button, a, summary, [role=button], [role=tab], [role=menuitem], [role=menuitemradio], [role=option]";
const button = (target: EventTarget | null) => (target instanceof Element ? target.closest<HTMLElement>(PRESSABLE) : null);

function playAll(icons: Iterable<Element>, how: "play" | "press" | "greet" = "play"): void {
  for (const svg of icons) if (!isSign(svg)) all.get(svg)?.[how]();
}

function playIn(place: Element | null, how?: "play" | "press"): void {
  if (place && !place.matches(":disabled, [aria-disabled='true']")) playAll(place.querySelectorAll("svg.ic"), how);
}

/** Moves the icon of a place in the navigation, because something happened there: a new mail for the inbox. */
export const nudge = (name: IconName): void => playAll(document.querySelectorAll(`nav svg.ic[data-icon="${name}"]`));

/**
 * Moves the icons in a place that a finger has just reached without a click: the tab below the mark of the tab bar, the
 * sign behind a pulled row once letting go would do what it says. On a touch screen that stands for pointing.
 */
export const stir = (place: Element | null | undefined): void => playAll(place?.querySelectorAll("svg.ic") ?? []);

/** A sheet opens: warnings and check marks in it move once, as those do that show up on an open page. */
export const greet = (place: Element): void => playAll(place.querySelectorAll("svg.ic"), "greet");

let listening = false;

/**
 * Icons move when somebody points at their button, reaches it with the keyboard or presses it. A finger cannot point, so
 * there they move when it comes down on the button. One listener for all of them.
 */
function listen(): void {
  if (listening) return;
  listening = true;
  let over: Element | null = null;
  let soon: ReturnType<typeof setTimeout> | undefined;
  document.addEventListener("pointerover", (event) => {
    if (event.pointerType === "touch") return;
    const now = button(event.target);
    if (now === over) return;
    over = now;
    clearTimeout(soon);
    if (now) soon = setTimeout(() => playIn(now), PASSING);
  });
  document.documentElement.addEventListener("pointerleave", () => {
    over = null;
    clearTimeout(soon);
  });
  // Before the finger lets go, because then the page may already show something else. A quick tap is left to the click.
  let landing: ReturnType<typeof setTimeout> | undefined;
  const lift = () => clearTimeout(landing);
  document.addEventListener(
    "pointerdown",
    (event) => {
      lift();
      if (event.pointerType !== "touch" || !event.isPrimary) return;
      const place = button(event.target);
      if (place) landing = setTimeout(() => playIn(place), LANDING);
    },
    { capture: true },
  );
  document.addEventListener("pointerup", lift, { capture: true });
  document.addEventListener("pointercancel", lift, { capture: true });
  // The focus also moves by itself, back to its button when a sheet closes. Then nobody reached for the button.
  let stepped = -Infinity;
  document.addEventListener("keydown", ({ key }) => void (/^(Tab|Arrow)/.test(key) && (stepped = performance.now())), { capture: true });
  document.addEventListener("focusin", ({ target }) => {
    if (target instanceof HTMLInputElement) playAll(target.parentElement?.querySelectorAll(":scope > svg.ic") ?? []);
    else if (performance.now() - stepped < STEP) playIn(button(target));
  });
  // Before the button does its work, because then its icon may already be another one.
  document.addEventListener("click", (event) => playIn(button(event.target), "press"), { capture: true });
}
