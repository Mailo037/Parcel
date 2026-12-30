import type { Attachment } from "svelte/attachments";
import type { IconName } from "$lib/ui/icons";

export interface MenuItem {
  text: string;
  icon: IconName;
  danger?: boolean;
  /** One of several, and this is the one right now. Items that say so become a choice. */
  chosen?: boolean;
  act: () => void;
}
/** Items in groups. A small space separates the groups, dangerous things come last. */
export type MenuGroups = MenuItem[][];

const HOLD = 480;
const DRIFT = 10;

/** The one menu of the app. Right click, long press and the three dots all open it. */
class Menu {
  open = $state(false);
  groups = $state.raw<MenuGroups>([]);
  /** What the menu is about, when that is not clear from what lies under the finger. */
  head = $state("");
  x = $state(0);
  y = $state(0);

  show(groups: MenuGroups, x: number, y: number, head = ""): void {
    this.groups = groups.filter((group) => group.length > 0);
    if (this.groups.length === 0) return;
    this.x = x;
    this.y = y;
    this.head = head;
    this.open = true;
  }

  /** Opens under a button, lined up with its end. */
  under(button: HTMLElement, groups: MenuGroups): void {
    const box = button.getBoundingClientRect();
    const rtl = getComputedStyle(button).direction === "rtl";
    this.show(groups, rtl ? box.left : box.right - 248, box.bottom + 6);
  }

  close(): void {
    this.open = false;
  }
}

export const menu = new Menu();

/** A finger that an element inside has taken. */
const taken = new WeakSet<Event>();

/** Gives an element its menu on right click and on long press. With one inside another, the inner one opens. */
export function holds(groups: () => MenuGroups, head?: () => string): Attachment<HTMLElement> {
  return (el) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let held = false;
    let x = 0;
    let y = 0;
    /** Inside of the frame of a mail, places count from its corner. */
    const show = (x: number, y: number) => {
      const frame = el.ownerDocument.defaultView?.frameElement?.getBoundingClientRect();
      menu.show(groups(), x + (frame?.left ?? 0), y + (frame?.top ?? 0), head?.());
    };
    const open = (event: MouseEvent) => {
      event.preventDefault();
      event.stopPropagation();
      clearTimeout(timer);
      if (!held) show(event.clientX, event.clientY);
    };
    const down = (event: PointerEvent) => {
      held = false;
      if (event.pointerType === "mouse" || taken.has(event)) return;
      taken.add(event);
      x = event.clientX;
      y = event.clientY;
      clearTimeout(timer);
      timer = setTimeout(() => {
        held = true;
        navigator.vibrate?.(12);
        show(x, y);
      }, HOLD);
    };
    const move = (event: PointerEvent) => {
      if (Math.abs(event.clientX - x) + Math.abs(event.clientY - y) > DRIFT) clearTimeout(timer);
    };
    const up = () => clearTimeout(timer);
    // The click that ends a long press must not open the thing underneath.
    const click = (event: MouseEvent) => {
      if (!held) return;
      held = false;
      event.preventDefault();
      event.stopPropagation();
    };
    el.addEventListener("contextmenu", open);
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);
    el.addEventListener("click", click, true);
    return () => {
      clearTimeout(timer);
      el.removeEventListener("contextmenu", open);
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      el.removeEventListener("click", click, true);
    };
  };
}
