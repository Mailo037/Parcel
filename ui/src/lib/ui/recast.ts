import { flushSync } from "svelte";

const TIME = 240;
const EASE = "cubic-bezier(0.22, 0.8, 0.3, 1)";
const running = new Set<Animation>();

/**
 * Changes how the whole app looks: the view, the sidebar, the theme. Everything takes its new place at once, and only
 * then the panels slide there from where they were. If sizes changed bit by bit, the browser would lay out every row
 * and the open mail anew for each picture on the screen, and that stutters.
 */
export function recast(change: () => void): void {
  const root = document.documentElement;
  const panels = [...root.querySelectorAll<HTMLElement>(".body > .panel")];
  const before = panels.map((panel) => panel.getBoundingClientRect());
  for (const animation of running) animation.cancel();
  running.clear();

  // Nothing else moves meanwhile. Reading a size makes the browser take over the new look before movements are allowed again.
  root.dataset.recast = "";
  flushSync(change);
  void root.offsetHeight;
  const after = panels.map((panel) => panel.getBoundingClientRect());
  delete root.dataset.recast;

  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const play = (el: Element, from: Keyframe) => {
    const animation = el.animate([from, {}], { duration: TIME, easing: EASE });
    running.add(animation);
    animation.onfinish = () => running.delete(animation);
  };
  panels.forEach((panel, index) => {
    const [old, now] = [before[index]!, after[index]!];
    if (!panel.isConnected || now.width === 0) return;
    if (Math.abs(old.left - now.left) >= 1) play(panel, { transform: `translateX(${old.left - now.left}px)` });
    // Its lines broke anew, which nobody has to see.
    if (Math.abs(old.width - now.width) >= 1) for (const child of panel.children) play(child, { opacity: 0.2 });
  });
}
