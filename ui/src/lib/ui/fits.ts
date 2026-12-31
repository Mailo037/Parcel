import type { Attachment } from "svelte/attachments";

/** Below this part of its size a line is cut instead. */
const LEAST = 0.7;

/** A line that is too long for its place gets smaller. `text` is what it says, so that it is measured anew with other words. */
export const fits =
  (_text: string): Attachment<HTMLElement> =>
  (el) => {
    const measure = () => {
      if (el.style.fontSize) el.style.fontSize = "";
      const part = el.clientWidth / el.scrollWidth;
      if (part < 1) el.style.fontSize = `${Math.max(LEAST, Math.floor(part * 100) / 100)}em`;
    };
    measure();
    // Its own size changes with every answer, that of its place does not.
    const observer = new ResizeObserver(measure);
    observer.observe(el.parentElement!);
    return () => observer.disconnect();
  };
