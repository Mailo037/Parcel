import type { Attachment } from "svelte/attachments";
import type { IconName } from "$lib/ui/icons";

export interface MenuItem {
  text: string;
  icon: IconName;
  danger?: boolean;
  act: () => void;
}
/** Items in groups. A line separates the groups. Dangerous things come last, in a group of their own. */
export type MenuGroups = MenuItem[][];

const HOLD = 480;
const DRIFT = 10;

/** The one menu of the app. Right click, long press and the three dots all open it. */
class Menu {
  open = $state(false);
  groups = $state.raw<MenuGroups>([]);
  x = $state(0);
  y = $state(0);
  /** `x` is where the menu ends, not where it begins. */
  ends = $state(false);

  show(groups: MenuGroups, x: number, y: number, ends = false): void {
    this.groups = groups.filter((group) => group.length > 0);
    if (this.groups.length === 0) return;
    this.x = x;
    this.y = y;
    this.ends = ends;
    this.open = true;
  }

  /** Opens under a button, lined up with its end. */
  under(button: HTMLElement, groups: MenuGroups): void {
    const box = button.getBoundingClientRect();
    const rtl = getComputedStyle(button).direction === "rtl";
    this.show(groups, rtl ? box.left : box.right, box.bottom + 6, !rtl);
  }

  close(): void {
    this.open = false;
  }
}

export const menu = new Menu();

/** The press that an element inside of another one took already. */
let taken: Event | undefined;

/** A finger marks text with a long press, and only the browser's own menu can copy marked text or the address of a link. */
function isText(event: MouseEvent): boolean {
  const target = event.target as Element;
  if (!target.closest("[data-selectable]")) return false;
  return (event as PointerEvent).pointerType === "touch" || target.closest("a[href]") !== null || Boolean(getSelection()?.toString());
}

/** Gives an element its menu on right click and on long press. Of two elements inside each other the inner one opens its menu. */
export function holds(groups: () => MenuGroups): Attachment<HTMLElement> {
  return (el) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let held = false;
    let x = 0;
    let y = 0;
    const open = (event: MouseEvent) => {
      if (isText(event)) return;
      event.preventDefault();
      event.stopPropagation();
      clearTimeout(timer);
      if (!held) menu.show(groups(), event.clientX, event.clientY);
    };
    const down = (event: PointerEvent) => {
      held = false;
      if (event.pointerType === "mouse" || taken === event || isText(event)) return;
      taken = event;
      x = event.clientX;
      y = event.clientY;
      clearTimeout(timer);
      timer = setTimeout(() => {
        held = true;
        navigator.vibrate?.(12);
        menu.show(groups(), x, y);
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
