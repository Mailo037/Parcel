import type { Attachment } from "svelte/attachments";
import { lasts } from "./elastic";

/** Below this a change is a part of a movement that runs already. */
const JUMP = 24;

/**
 * The element follows the height of its only child. When the content is exchanged, it glides to the new height.
 * While it glides it carries `data-glide`, so a scroll bar does not flash up for the moment the content is taller.
 */
export const grow: Attachment<HTMLElement> = (el) => {
  const child = el.firstElementChild;
  if (!child) return;
  let last = 0;
  let settle: ReturnType<typeof setTimeout> | undefined;
  const size = new ResizeObserver(([entry]) => {
    const height = entry!.borderBoxSize[0]!.blockSize;
    // Nobody sees a closed sheet, so nothing has to glide in there.
    const glides = last > 0 && Math.abs(height - last) > JUMP && !el.closest("[inert]");
    el.style.transitionDuration = glides ? "" : "0s";
    el.style.height = `${height}px`;
    last = height;
    if (glides) {
      el.dataset.glide = "true";
      clearTimeout(settle);
      settle = setTimeout(() => delete el.dataset.glide, lasts("spring"));
    }
  });
  size.observe(child, { box: "border-box" });
  return () => {
    size.disconnect();
    clearTimeout(settle);
    delete el.dataset.glide;
  };
};
