import type { Attachment } from "svelte/attachments";

/** Below this a change is a part of a movement that runs already. */
const JUMP = 24;

/** The element follows the height of its only child. When the content is exchanged, it glides to the new height. */
export const grow: Attachment<HTMLElement> = (el) => {
  const child = el.firstElementChild;
  if (!child) return;
  let last = 0;
  const size = new ResizeObserver(([entry]) => {
    const height = entry!.borderBoxSize[0]!.blockSize;
    // Nobody sees a closed sheet, so nothing has to glide in there.
    const glides = last > 0 && Math.abs(height - last) > JUMP && !el.closest("[inert]");
    el.style.transitionDuration = glides ? "" : "0s";
    el.style.height = `${height}px`;
    last = height;
  });
  size.observe(child, { box: "border-box" });
  return () => size.disconnect();
};
