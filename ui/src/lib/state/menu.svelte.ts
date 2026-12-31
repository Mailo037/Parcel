import type { Attachment } from "svelte/attachments";
import { feel } from "$lib/feel";
import { takes, wants } from "$lib/ui/drag";
import type { IconName } from "$lib/ui/icons";

export interface MenuItem {
  text: string;
  icon: IconName;
  danger?: boolean;
  /** One of several, and this is the one right now. Items that say so become a choice. */
  chosen?: boolean;
  /** On or off, and several of a group can be on at once. A tap turns it over, and the menu stays open. */
  checked?: boolean;
  act: () => void;
}
/** Items in groups. A line separates the groups. Dangerous things come last, in a group of their own. */
export type MenuGroups = MenuItem[][];

/** What a menu is about, when that is not clear from what lies under the finger. The first part is always shown whole. */
export type MenuHead = readonly [string, string?];

const HOLD = 480;
const DRIFT = 10;

/** The one menu of the app. Right click, long press and the three dots all open it. */
class Menu {
  open = $state(false);
  groups = $state.raw<MenuGroups>([]);
  /** Counts the menus that opened. A new one gets new rows, one that only changes keeps them. */
  opened = $state(0);
  head = $state.raw<MenuHead | undefined>();
  x = $state(0);
  y = $state(0);
  /** `x` is where the menu ends, not where it begins. */
  ends = $state(false);

  show(groups: MenuGroups, x: number, y: number, { head, ends = false }: { head?: MenuHead; ends?: boolean } = {}): void {
    this.groups = groups.filter((group) => group.length > 0);
    if (this.groups.length === 0) return;
    this.x = x;
    this.y = y;
    this.head = head;
    this.ends = ends;
    this.opened++;
    this.open = true;
  }

  /** Opens under a button, lined up with its end. */
  under(button: HTMLElement, groups: MenuGroups): void {
    const box = button.getBoundingClientRect();
    const rtl = getComputedStyle(button).direction === "rtl";
    this.show(groups, rtl ? box.left : box.right, box.bottom + 6, { ends: !rtl });
  }

  /** Turns a checked item over, and the menu shows it at once. */
  turn(item: MenuItem): void {
    item.act();
    this.groups = this.groups.map((group) => group.map((other) => (other === item ? { ...other, checked: !other.checked } : other)));
  }

  close(): void {
    this.open = false;
  }
}

export const menu = new Menu();

/** The press that an element inside of another one took already. */
let taken: Event | undefined;

/** A finger marks text with a long press, and only the browser's own menu can copy marked text. */
function isText(event: MouseEvent, el: HTMLElement): boolean {
  const target = event.target as Element;
  const touch = (event as PointerEvent).pointerType === "touch";
  const text = target.closest("[data-selectable]");
  const inFrame = el.ownerDocument !== document;
  if (!text && !inFrame) return false;
  const selection = el.ownerDocument.getSelection();
  const marked = !touch && Boolean(selection?.toString()) && selection!.getRangeAt(0).intersectsNode(el);
  // A link in the text has a menu of its own, also for a finger.
  if (inFrame || text!.contains(el)) return marked;
  return touch || marked || target.closest("a[href]") !== null;
}

/** Gives an element its menu on right click and on long press. Of two elements inside each other the inner one opens its menu. */
export function holds(groups: () => MenuGroups, head?: () => MenuHead): Attachment<HTMLElement> {
  return (el) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let held = false;
    let x = 0;
    let y = 0;
    /** Inside of the frame of a mail, places count from its corner. */
    const show = (x: number, y: number) => {
      const frame = el.ownerDocument.defaultView?.frameElement?.getBoundingClientRect();
      menu.show(groups(), x + (frame?.left ?? 0), y + (frame?.top ?? 0), { head: head?.() });
    };
    const open = (event: MouseEvent) => {
      if (isText(event, el)) return;
      event.preventDefault();
      event.stopPropagation();
      clearTimeout(timer);
      if (held) return;
      takes(lose);
      show(event.clientX, event.clientY);
    };
    /** Something else has taken the finger. */
    const lose = () => clearTimeout(timer);
    const down = (event: PointerEvent) => {
      held = false;
      if (event.pointerType === "mouse" || event.isPrimary === false || taken === event || isText(event, el)) return;
      taken = event;
      wants(event, lose);
      x = event.clientX;
      y = event.clientY;
      clearTimeout(timer);
      timer = setTimeout(() => {
        held = true;
        takes(lose);
        feel("hold");
        show(x, y);
      }, HOLD);
    };
    const move = (event: PointerEvent) => {
      if (Math.abs(event.clientX - x) + Math.abs(event.clientY - y) > DRIFT) clearTimeout(timer);
    };
    const up = () => clearTimeout(timer);
    // The click that ends a long press must not open the thing underneath. One without a pointer comes from a keyboard.
    const click = (event: MouseEvent) => {
      if (!held || event.detail === 0) return;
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
