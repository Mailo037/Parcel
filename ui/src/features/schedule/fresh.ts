import type { Attachment } from "svelte/attachments";

/** New content fades in instead of popping up. */
export const fresh: Attachment<HTMLElement> = (el) => {
  el.classList.add("fresh");
  void el.offsetHeight;
  el.classList.remove("fresh");
};
