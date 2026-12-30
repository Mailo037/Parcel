import type { Attachment } from "svelte/attachments";

const REACH = 28;

/** Scrolls smoothly, or at once for whoever wants less movement. */
export function glide(el: HTMLElement, top: number): void {
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  el.scrollTo({ top, behavior: calm ? "auto" : "smooth" });
}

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
