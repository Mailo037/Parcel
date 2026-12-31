import { flushSync } from "svelte";
import { relook } from "./marks.svelte";

const TIME = 240;
const EASE = "cubic-bezier(0.22, 0.8, 0.3, 1)";
const running = new Set<Animation>();

/** Starts one movement. */
type Move = () => void;
/** Looks at the new places and says what has to move. All of them look before the first thing moves. */
type Compare = () => Move[];

function start(el: Element, steps: Keyframe[], part?: string): void {
  const animation = el.animate(steps, { duration: TIME, easing: EASE, ...(part && { pseudoElement: part }) });
  running.add(animation);
  animation.onfinish = () => running.delete(animation);
}
const play = (el: Element, from: Keyframe, to: Keyframe = {}) => start(el, [from, to]);
/** Gives something its passing look until everything stands still. */
const hold = (el: Element, look: Keyframe) => play(el, look, look);

/** Puts everything at once where it is going to. */
export function settle(): void {
  for (const animation of running) animation.cancel();
  running.clear();
}

/**
 * In every scrolled list, the uppermost mail that shows. The rows change their height with the view,
 * and without this other mails would be on the screen afterwards. Returns what puts them back.
 */
function holdLists(root: Element): Move[] {
  return [...root.querySelectorAll<HTMLElement>(".scroll, .snaps")].flatMap((list) => {
    if (list.scrollTop === 0) return [];
    const edge = list.getBoundingClientRect().top;
    const from = (row: HTMLElement) => row.getBoundingClientRect().top - list.getBoundingClientRect().top;
    const first = [...list.querySelectorAll<HTMLElement>("[data-mail], [data-key]")].find(
      (row) => row.getBoundingClientRect().bottom > edge,
    );
    if (!first) return [];
    const place = from(first);
    return [() => (list.scrollTop += from(first) - place)];
  });
}

/** Text gets the width that it is going to have, so its lines break anew only once and not in every picture on the way. */
function once(text: Element): Move {
  const { width } = text.getBoundingClientRect();
  return () => hold(text, { width: `${width}px`, flexBasis: `${width}px`, flexGrow: 0 });
}

/** The bars, the sidebar and the list grow or shrink, and what stands beside or below them follows by itself. */
function sizes(app: Element): Compare {
  const parts = [...app.querySelectorAll(".top, .body > .side, .body > .panel, .body > .panel > :is(.head, .tools, .unf)")];
  const before = parts.map((part) => part.getBoundingClientRect());
  return () =>
    parts.flatMap((part, index) => {
      const [old, now] = [before[index]!, part.getBoundingClientRect()];
      if (now.width === 0) return [];
      const side = part.matches(".body > *") ? "width" : "height";
      // What fills the rest of the window gets its width from the others.
      if (Math.abs(old[side] - now[side]) < 1 || getComputedStyle(part).flexGrow !== "0") return [];
      const as = (size: number) => ({ [side]: `${size}px`, ...(side === "width" && { flexBasis: `${size}px` }) });
      const moves = [() => play(part, as(old[side]), as(now[side]))];
      // The note above the list breaks its lines anew only once.
      const note = part.querySelector(":scope > * > .mbnote > span");
      if (note) moves.push(once(note));
      return moves;
    });
}

/** What stands in the sidebar and in the list glides up or down to its new place there. */
function places(app: Element): Compare {
  const [scrolled, below] = [".body > .side .navs, .body > .panel .rows", ".body > .side"];
  const groups = [...app.querySelectorAll(`${scrolled}, ${below}`)].map((box) => {
    // What stands below the scrolled part of the sidebar keeps to the lower edge.
    const [edge, inside] = box.matches(below)
      ? (["bottom", ":scope > .navs ~ .nav"] as const)
      : (["top", ".boxnav, :not(.boxnav) > .nav, h2, .row, .spot"] as const);
    const items = [...box.querySelectorAll(inside)];
    return { box, edge, items, around: box.getBoundingClientRect(), before: items.map((item) => item.getBoundingClientRect()) };
  });
  const shows = (item: DOMRect, box: DOMRect) => item.bottom > box.top && item.top < box.bottom;
  return () =>
    groups.flatMap(({ box, edge, items, around, before }) => {
      const room = box.getBoundingClientRect();
      return items.flatMap((item, index) => {
        const [old, now] = [before[index]!, item.getBoundingClientRect()];
        if (now.height === 0 || !(shows(old, around) || shows(now, room))) return [];
        const moves: Move[] = [];
        const way = old.top - around[edge] - (now.top - room[edge]);
        if (Math.abs(way) >= 1) moves.push(() => play(item, { transform: `translateY(${way}px)` }));
        // A row that gets taller shows its new lines only as far as the next one has made room.
        const more = now.height - old.height;
        if (more >= 1 && item.matches(".row, .rows > .spot")) {
          const { borderRadius } = getComputedStyle(item);
          const cut = (by: number) => ({ clipPath: `inset(0 0 ${by}px round ${borderRadius})` });
          moves.push(() => play(item, cut(more), cut(0)));
        }
        return moves;
      });
    });
}

/** The icons stay as they are. The edge of the sidebar uncovers the names or covers them, and takes the numbers along. */
function names(side: Element): Compare {
  const rtl = getComputedStyle(side).direction === "rtl";
  /** Where something is, seen from the upper corner at the end of what it lies in. */
  const place = (el: Element) => {
    const [own, around] = [el.getBoundingClientRect(), el.parentElement!.getBoundingClientRect()];
    const end = rtl ? own.left - around.left : around.right - own.right;
    return {
      end,
      top: own.top - around.top,
      x: (rtl ? 1 : -1) * (end + own.width / 2),
      y: own.top - around.top + own.height / 2,
    };
  };
  const width = side.getBoundingClientRect().width;
  const marks = [...side.querySelectorAll(".num, .trouble")];
  const before = marks.map(place);
  const title = side.querySelector("h2");
  const words = title?.firstElementChild;
  const line = "::before";
  const strength = (el: Element, part?: string) => Number(getComputedStyle(el, part).opacity);
  const old = title && words && { line: strength(title, line), words: strength(words), y: place(words).y };
  return () => {
    if (Math.abs(side.getBoundingClientRect().width - width) < 1) return [];
    const moves = [...side.querySelectorAll("button .lab")].map((label) => {
      // The number lies above the entry meanwhile, or it would be pushed over the edge. The name ends in front of it.
      const own = label.closest(".boxnav, button")!.querySelectorAll(".num, .trouble");
      const room = Math.max(0, ...[...own].map((mark) => mark.getBoundingClientRect().width));
      return () => hold(label, { opacity: 1, textOverflow: "clip", marginInlineEnd: `${room}px` });
    });
    marks.forEach((mark, index) => {
      if (!mark.isConnected) return;
      const [from, to] = [before[index]!, place(mark)];
      const at = { position: "absolute", insetInlineEnd: `${to.end}px`, top: `${to.top}px` };
      moves.push(() => play(mark, { ...at, transform: `translate(${from.x - to.x}px, ${from.y - to.y}px)` }, at));
    });
    if (old && title && words) {
      const [way, now] = [old.y - place(words).y, { line: strength(title, line), words: strength(words) }];
      // First one of them goes, then the other one comes. Together they would look like a word struck through.
      const swap = (from: number, to: number) => [{ opacity: from }, { opacity: Math.min(from, to), offset: 0.5 }, { opacity: to }];
      moves.push(() => start(title, swap(old.line, now.line), line));
      moves.push(() => start(words, swap(old.words, now.words)));
      moves.push(() => play(words, { textOverflow: "clip", transform: `translateY(${way}px)` }, { textOverflow: "clip" }));
    }
    return moves;
  };
}

/**
 * The open mail gets a new width. Its look depends on that in steps, and its lines break anew. Both happen once, at the
 * start: the panel already measures what it is going to, and only its edge and what reaches up to it take their time.
 */
function openMail(app: Element): Compare {
  const panel = app.querySelector(".body > .read");
  const paper = panel?.querySelector(".face");
  if (!panel) return () => [];
  // On its way to more width the panel is cut off. What lies in it is as wide as what shows.
  const before = (panel.firstElementChild ?? panel).getBoundingClientRect().width;
  const height = paper?.getBoundingClientRect().height ?? 0;
  return () => {
    const { width } = panel.getBoundingClientRect();
    const less = before - width;
    if (width === 0) return [];
    const { borderRadius, direction } = getComputedStyle(panel);
    const moves: Move[] = [];
    if (less >= 1) moves.push(() => play(panel, { paddingInlineEnd: `${less}px` }, { paddingInlineEnd: "0px" }));
    if (less <= -1) {
      const own = { flexGrow: 0, flexShrink: 0, flexBasis: `${width}px` };
      const cut = (by: number) => ({ clipPath: `inset(${direction === "rtl" ? `0 0 0 ${by}px` : `0 ${by}px 0 0`} round ${borderRadius})` });
      moves.push(() => play(panel, { ...own, ...cut(-less) }, { ...own, ...cut(0) }));
    }
    if (moves.length > 0) {
      for (const part of panel.children) moves.push(() => play(part, { width: `${before}px` }, { width: `${width}px` }));
      for (const text of panel.querySelectorAll(".who, .text")) moves.push(once(text));
      for (const letter of panel.querySelectorAll(".letter")) moves.push(() => hold(letter, { overflowX: "hidden" }));
    }
    const now = paper?.getBoundingClientRect().height ?? 0;
    if (paper && (moves.length > 0 || Math.abs(height - now) >= 1)) {
      const as = (size: number) => ({ height: `${size}px`, overflow: "hidden" });
      moves.push(() => play(paper, as(height), as(now)));
    }
    return moves;
  };
}

/** On the phone the sheet with the mail, the tab bar and the sheet of folders glide as a whole. */
function sheets(root: Element): Compare {
  const parts = [...root.querySelectorAll('.plist[data-shown="true"] .sheetbox, .dock, .pfold')];
  /** The upper edge that shows. A sheet that is scrolled begins far above it. */
  const place = (part: Element) => {
    const { left, top, width } = part.getBoundingClientRect();
    const page = part.closest(".snaps");
    return { mid: left + width / 2, top: page ? Math.max(top, page.getBoundingClientRect().top) : top, width };
  };
  const before = parts.map(place);
  return () =>
    parts.flatMap((part, index) => {
      const [old, now] = [before[index]!, place(part)];
      const [x, y] = [old.mid - now.mid, old.top - now.top];
      if (now.width === 0 || (Math.abs(x) < 1 && Math.abs(y) < 1)) return [];
      return [() => play(part, { transform: `translate(${x}px, ${y}px)` })];
    });
}

/**
 * Changes how the whole app looks: the view, the sidebar, the theme. Everything takes its new look at once and then
 * glides from its old place to the new one. Nothing is hidden or faded meanwhile, because that looks like a flicker.
 */
export function recast(change: () => void): void {
  const root = document.documentElement;
  const side = root.querySelector(".body > .side");
  const compare = side ? [sizes(root), places(root), names(side), openMail(root)] : [sheets(root)];
  const lists = holdLists(root);
  settle();

  // Nothing else moves meanwhile. Reading a size makes the browser take over the new look before movements are allowed again.
  root.dataset.recast = "";
  try {
    flushSync(change);
    relook();
    void root.offsetHeight;
    for (const back of lists) back();
  } finally {
    delete root.dataset.recast;
  }
  if (side?.isConnected === false || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  for (const move of compare.flatMap((look) => look())) move();
}
