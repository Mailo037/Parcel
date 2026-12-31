import type { Attachment } from "svelte/attachments";
import { ease, lasts, still } from "./elastic";

const REACH = 28;

/** Pages that glide now, with their goal and the way to stop. */
const gliding = new WeakMap<HTMLElement, { goal: number; stop: () => void }>();

/**
 * Scrolls on the glide spring, or at once for whoever wants less movement.
 * Every frame sets the place anew: the browser that brings the caret into sight on a key would stop a smooth scroll halfway,
 * and a page that snaps would then fall onto the next step. Snapping waits until the page has arrived. A finger stops it.
 */
export function glide(el: HTMLElement, top: number): void {
  const goal = Math.round(Math.max(0, Math.min(top, el.scrollHeight - el.clientHeight)));
  // Asked again on the way, as with every key, it goes on without beginning anew.
  const now = gliding.get(el);
  if (now?.goal === goal) return;
  now?.stop();
  if (Math.abs(el.scrollTop - goal) < 1) return;
  if (still()) {
    el.scrollTop = goal;
    return;
  }
  const from = el.scrollTop;
  const time = lasts("glide");
  const curve = ease("glide");
  const begun = performance.now();
  let frame = 0;
  el.style.scrollSnapType = "none";
  const stop = () => {
    cancelAnimationFrame(frame);
    el.style.scrollSnapType = "";
    el.removeEventListener("touchstart", stop);
    el.removeEventListener("wheel", stop);
    gliding.delete(el);
  };
  const step = (now: number) => {
    const part = Math.min(1, (now - begun) / time);
    el.scrollTop = from + (goal - from) * curve(part);
    if (part < 1) frame = requestAnimationFrame(step);
    else stop();
  };
  el.addEventListener("touchstart", stop, { passive: true });
  el.addEventListener("wheel", stop, { passive: true });
  gliding.set(el, { goal, stop });
  frame = requestAnimationFrame(step);
}

/** How far each page was scrolled. A new list that is shorter has moved the page already when one could ask it. */
const stood = new WeakMap<HTMLElement, number>();

/**
 * A new list in the sheet of a phone page begins at the top. The one before it stays where it is until it has gone.
 * Stands before everything else that looks at the list.
 */
export const begins: Attachment<HTMLElement> = (el) => {
  const page = el.closest<HTMLElement>(".snaps");
  if (!page) return;
  const past = stood.get(page) ?? page.scrollTop;
  if (past > 0) {
    for (const old of el.parentElement!.querySelectorAll<HTMLElement>(":scope > [inert]")) {
      old.style.top = `${-past}px`;
      old.style.clipPath = `inset(${past}px 0 0)`;
    }
    page.scrollTop = 0;
  }
  const note = () => void stood.set(page, page.scrollTop);
  note();
  page.addEventListener("scroll", note, { passive: true });
  return () => page.removeEventListener("scroll", note);
};

/** Scroll frame: fades only the side where there is more to scroll. Goes with the class `scroll`. */
export const fadeEdges: Attachment<HTMLElement> = (el) => {
  const update = () => {
    el.style.setProperty("--ft", `${Math.min(REACH, el.scrollTop)}px`);
    el.style.setProperty("--fb", `${Math.min(REACH, Math.max(0, el.scrollHeight - el.clientHeight - el.scrollTop))}px`);
  };
  el.addEventListener("scroll", update, { passive: true });
  const size = new ResizeObserver(update);
  size.observe(el);
  // What lies inside can grow without a change in the document, a picture for example, or the frame of a mail.
  const seen = new WeakSet<Element>();
  const look = () => {
    for (const child of el.children) {
      if (!seen.has(child)) size.observe(child);
      seen.add(child);
    }
    update();
  };
  const content = new MutationObserver(look);
  content.observe(el, { childList: true, subtree: true, characterData: true });
  look();
  return () => {
    el.removeEventListener("scroll", update);
    size.disconnect();
    content.disconnect();
  };
};
