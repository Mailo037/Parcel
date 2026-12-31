import { flushSync } from "svelte";
import { easing, lasts } from "./elastic";

/** What moves as a whole: the panels of the desktop, and on the phone the list, the tab bar and the sheet of folders. */
const PARTS = [".body > .side", ".body > .panel", '.plist[data-shown="true"] > .sheetbox', ".dock", ".pfold"].join();
const running = new Set<Animation>();

/**
 * In every scrolled list, the uppermost mail that shows. The rows change their height with the view,
 * and without this other mails would be on the screen afterwards. Returns what puts them back.
 */
function holdLists(root: Element): (() => void)[] {
  return [...root.querySelectorAll<HTMLElement>(".scroll")].flatMap((list) => {
    if (list.scrollTop === 0) return [];
    const edge = list.getBoundingClientRect().top;
    const from = (row: HTMLElement) => row.getBoundingClientRect().top - list.getBoundingClientRect().top;
    const first = [...list.querySelectorAll<HTMLElement>("[data-mail]")].find((row) => row.getBoundingClientRect().bottom > edge);
    if (!first) return [];
    const place = from(first);
    return [() => (list.scrollTop += from(first) - place)];
  });
}

/**
 * Changes how the whole app looks: the view, the sidebar, the theme. Everything takes its new place at once, and only
 * then the parts slide there from where they were. If sizes changed bit by bit, the browser would lay out every row
 * and the open mail anew for each picture on the screen, and that stutters.
 */
export function recast(change: () => void): void {
  const root = document.documentElement;
  const parts = [...root.querySelectorAll<HTMLElement>(PARTS)];
  const before = parts.map((part) => part.getBoundingClientRect());
  const lists = holdLists(root);
  for (const animation of running) animation.cancel();
  running.clear();

  // Nothing else moves meanwhile. Reading a size makes the browser take over the new look before movements are allowed again.
  root.dataset.recast = "";
  try {
    flushSync(change);
    void root.offsetHeight;
    for (const back of lists) back();
  } finally {
    delete root.dataset.recast;
  }
  const after = parts.map((part) => part.getBoundingClientRect());

  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const play = (el: Element, from: Keyframe) => {
    const animation = el.animate([from, {}], { duration: lasts("glide"), easing: easing("glide") });
    running.add(animation);
    animation.onfinish = () => running.delete(animation);
  };
  parts.forEach((part, index) => {
    const [old, now] = [before[index]!, after[index]!];
    if (!part.isConnected || now.width === 0) return;
    // The side where reading begins. The other one also moves when the part gets another width.
    const start = getComputedStyle(part).direction === "rtl" ? "right" : "left";
    const [x, y] = [old[start] - now[start], old.top - now.top];
    if (Math.abs(x) >= 1 || Math.abs(y) >= 1) play(part, { transform: `translate(${x}px, ${y}px)` });
    // What is in it was laid out anew, which nobody has to see.
    if (Math.abs(old.width - now.width) >= 1 || Math.abs(old.height - now.height) >= 1)
      for (const child of part.children) play(child, { opacity: 0.2 });
  });
}
