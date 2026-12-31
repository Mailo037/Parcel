const GAP = 8;

interface Box {
  left: number;
  right: number;
  top: number;
  bottom: number;
}

/** Where a window of this size goes: below the anchor if there is room, otherwise above it, always inside the app. */
export function beside(
  anchor: Box | null,
  size: { width: number; height: number },
  room: { width: number; height: number },
  rtl = false,
): { x: number; y: number } {
  const inside = (at: number, length: number, space: number) => Math.max(GAP, Math.min(at, space - length - GAP));
  if (!anchor) return { x: (room.width - size.width) / 2, y: inside((room.height - size.height) / 2, size.height, room.height) };
  const [atLeft, atRight] = [anchor.left, anchor.right - size.width];
  const [start, end] = rtl ? [atRight, atLeft] : [atLeft, atRight];
  const below = anchor.bottom + GAP;
  return {
    x: inside(inside(start, size.width, room.width) === start ? start : end, size.width, room.width),
    y: inside(below + size.height + GAP <= room.height ? below : anchor.top - GAP - size.height, size.height, room.height),
  };
}
