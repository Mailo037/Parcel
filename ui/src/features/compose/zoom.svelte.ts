import type { Attachment } from "svelte/attachments";

export const MIN = 1;
export const MAX = 8;
/** Where a double tap or a press of a button goes. */
const STEP = 2;
const clamp = (value: number, low: number, high: number) => Math.min(high, Math.max(low, value));

/**
 * Zooming into a picture: with two fingers, the wheel, a double tap, buttons and keys. Pulled with one finger or the
 * mouse it moves. A text only grows: it scrolls by itself.
 */
export class Zoom {
  scale = $state(1);
  x = $state(0);
  y = $state(0);
  /** A step from a button or a double tap glides. A finger is followed at once. */
  gliding = $state(false);
  /** Only pictures move. */
  moves = true;
  #box: HTMLElement | null = null;

  reset(): void {
    this.scale = 1;
    this.x = 0;
    this.y = 0;
  }

  /** `at` is a place on the screen. Without one it is the middle of the box. */
  to(scale: number, at?: { x: number; y: number }, glide = false): void {
    const next = clamp(scale, MIN, MAX);
    this.gliding = glide;
    if (this.moves && this.#box) {
      const box = this.#box.getBoundingClientRect();
      // The place under the finger stays under it.
      const cx = (at?.x ?? box.left + box.width / 2) - (box.left + box.width / 2);
      const cy = (at?.y ?? box.top + box.height / 2) - (box.top + box.height / 2);
      this.x = cx - ((cx - this.x) * next) / this.scale;
      this.y = cy - ((cy - this.y) * next) / this.scale;
    }
    this.scale = next;
    this.#keep();
  }

  in(): void {
    this.to(this.scale * STEP, undefined, true);
  }

  out(): void {
    this.to(this.scale / STEP, undefined, true);
  }

  /** The picture never leaves the box further than it has to. */
  #keep(): void {
    if (!this.#box || !this.moves) return;
    const { width, height } = this.#box.getBoundingClientRect();
    const room = (size: number) => (size * (this.scale - 1)) / 2;
    this.x = clamp(this.x, -room(width), room(width));
    this.y = clamp(this.y, -room(height), room(height));
  }

  /** On the box around what is zoomed. */
  readonly attach: Attachment<HTMLElement> = (box) => {
    this.#box = box;
    const fingers = new Map<number, { x: number; y: number }>();
    let pinch: { distance: number; scale: number } | null = null;
    const distance = () => {
      const [a, b] = [...fingers.values()];
      return a && b ? Math.hypot(a.x - b.x, a.y - b.y) : 0;
    };
    const middle = () => {
      const all = [...fingers.values()];
      return { x: all.reduce((sum, p) => sum + p.x, 0) / all.length, y: all.reduce((sum, p) => sum + p.y, 0) / all.length };
    };

    const wheel = (event: WheelEvent) => {
      // A text scrolls with the wheel, and grows with Ctrl like every page.
      if (!this.moves && !event.ctrlKey) return;
      event.preventDefault();
      this.to(this.scale * Math.exp(-event.deltaY * (event.ctrlKey ? 0.01 : 0.002)), { x: event.clientX, y: event.clientY });
    };
    const down = (event: PointerEvent) => {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
      if (fingers.size === 2) pinch = { distance: distance(), scale: this.scale };
      // A text keeps its own scrolling for one finger.
      // A pointer that is already gone cannot be held.
      if (this.moves || fingers.size === 2) {
        try {
          box.setPointerCapture(event.pointerId);
        } catch {
          fingers.delete(event.pointerId);
        }
      }
    };
    const move = (event: PointerEvent) => {
      const last = fingers.get(event.pointerId);
      if (!last) return;
      const before = middle();
      fingers.set(event.pointerId, { x: event.clientX, y: event.clientY });
      if (pinch && fingers.size === 2) {
        const now = middle();
        if (this.moves) {
          this.x += now.x - before.x;
          this.y += now.y - before.y;
        }
        this.to((pinch.scale * distance()) / Math.max(1, pinch.distance), now);
      } else if (fingers.size === 1 && this.moves && this.scale > 1) {
        this.gliding = false;
        this.x += event.clientX - last.x;
        this.y += event.clientY - last.y;
        this.#keep();
      }
    };
    const up = (event: PointerEvent) => {
      fingers.delete(event.pointerId);
      if (fingers.size < 2) pinch = null;
    };
    const double = (event: MouseEvent) => {
      event.preventDefault();
      this.to(this.scale > 1 ? 1 : STEP * 1.25, { x: event.clientX, y: event.clientY }, true);
    };

    box.addEventListener("wheel", wheel, { passive: false });
    box.addEventListener("pointerdown", down);
    box.addEventListener("pointermove", move);
    box.addEventListener("pointerup", up);
    box.addEventListener("pointercancel", up);
    box.addEventListener("dblclick", double);
    return () => {
      this.#box = null;
      box.removeEventListener("wheel", wheel);
      box.removeEventListener("pointerdown", down);
      box.removeEventListener("pointermove", move);
      box.removeEventListener("pointerup", up);
      box.removeEventListener("pointercancel", up);
      box.removeEventListener("dblclick", double);
    };
  };
}
