import type { Attachment } from "svelte/attachments";

/** The label beside an icon of the folded sidebar. */
export const tip = $state({ open: false, text: "", x: 0, y: 0 });

export function tipped(text: () => string | null): Attachment<HTMLElement> {
  return (el) => {
    const show = () => {
      const label = text();
      if (label === null) return;
      const box = el.getBoundingClientRect();
      const rtl = getComputedStyle(el).direction === "rtl";
      Object.assign(tip, { open: true, text: label, x: rtl ? box.left - 10 : box.right + 10, y: (box.top + box.bottom) / 2 });
    };
    const hide = () => (tip.open = false);
    el.addEventListener("pointerenter", show);
    el.addEventListener("focus", show);
    el.addEventListener("pointerleave", hide);
    el.addEventListener("blur", hide);
    el.addEventListener("click", hide);
    return () => {
      hide();
      el.removeEventListener("pointerenter", show);
      el.removeEventListener("focus", show);
      el.removeEventListener("pointerleave", hide);
      el.removeEventListener("blur", hide);
      el.removeEventListener("click", hide);
    };
  };
}
