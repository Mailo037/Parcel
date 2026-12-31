import type { Attachment } from "svelte/attachments";

const REACH = 28;

/** Scrolls smoothly, or at once for whoever wants less movement. */
export function glide(el: HTMLElement, top: number): void {
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  el.scrollTo({ top, behavior: calm ? "auto" : "smooth" });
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
