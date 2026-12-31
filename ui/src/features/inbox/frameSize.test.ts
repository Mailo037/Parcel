import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { followSize, TALLEST } from "./frameSize";

/** jsdom lays nothing out, so the test says how tall and how wide the mail is in a frame of a given height. */
function stage(mail: { height: (frame: number) => number; width?: (zoom: number) => number }) {
  const frame = document.createElement("iframe");
  const doc = document.implementation.createHTMLDocument();
  const root = doc.documentElement;
  const inner = () => parseFloat(frame.style.height) || 0;
  let reads = 0;
  doc.body.getBoundingClientRect = () => {
    reads += 1;
    return { height: mail.height(inner()) } as DOMRect;
  };
  Object.defineProperty(root, "clientWidth", { get: () => 360 });
  Object.defineProperty(root, "scrollWidth", { get: () => Math.max(360, mail.width?.(Number(root.style.zoom)) ?? 0) });
  return { frame, doc, root, inner, reads: () => reads };
}

describe("the height of the frame", () => {
  let changed = () => {};
  let watching = false;
  const now = vi.spyOn(performance, "now");

  beforeEach(() => {
    now.mockReturnValue(5000);
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(call: () => void) {
          changed = () => watching && call();
        }
        observe = () => (watching = true);
        disconnect = () => (watching = false);
      },
    );
    vi.stubGlobal("requestAnimationFrame", (call: () => void) => (call(), 1));
  });
  afterEach(() => vi.unstubAllGlobals());

  it("follows any number of pictures that arrive at once", () => {
    let height = 100;
    const { frame, doc, inner } = stage({ height: () => height });
    followSize(frame, doc);
    for (let picture = 0; picture < 500; picture += 1) {
      height += 300;
      changed();
      expect(inner()).toBe(height);
    }
    expect(watching).toBe(true);
    expect(doc.documentElement.style.overflowY).toBe("");
  });

  it("stops a mail that pushes its frame and lets it scroll by itself", () => {
    const { frame, doc, root, inner, reads } = stage({ height: (frame) => frame + 32 });
    followSize(frame, doc);
    for (let step = 0; step < 1000; step += 1) changed();
    expect(watching).toBe(false);
    expect(reads()).toBeLessThan(100);
    expect(inner()).toBe(window.innerHeight + 32);
    expect(root.style.overflowY).toBe("auto");
  });

  it("also stops a scroll bar that comes and goes", () => {
    const { frame, doc, root } = stage({ height: (frame) => (frame > 400 ? 398 : 404) });
    followSize(frame, doc);
    for (let step = 0; step < 1000; step += 1) changed();
    expect(watching).toBe(false);
    expect(root.style.overflowY).toBe("auto");
  });

  it("shows a very long table to its end, and lets the frame scroll beyond the last pixel that browsers know", () => {
    const table = stage({ height: () => 171_343 });
    followSize(table.frame, table.doc);
    expect(table.inner()).toBe(171_343);
    expect(table.root.style.overflowY).toBe("");
    const endless = stage({ height: () => 30_000_000 });
    followSize(endless.frame, endless.doc);
    expect(endless.inner()).toBe(TALLEST);
    expect(endless.root.style.overflowY).toBe("auto");
  });

  it("shrinks a wide mail until it fits, but never below half of its size", () => {
    // Borders do not get thinner, so 623 pixels need a little more than their share.
    const wide = stage({ height: () => 400, width: (zoom) => Math.ceil(613 * zoom + 10) });
    followSize(wide.frame, wide.doc);
    expect(613 * Number(wide.root.style.zoom) + 10).toBeLessThanOrEqual(361);
    expect(Number(wide.root.style.zoom)).toBeGreaterThan(0.55);
    const wider = stage({ height: () => 400, width: (zoom) => 2000 * zoom });
    followSize(wider.frame, wider.doc);
    expect(wider.root.style.zoom).toBe("0.5");
  });

  it("does not shrink again and again for a box that grows with the room", () => {
    const padded = stage({ height: () => 400, width: (zoom) => 360 + 40 * zoom });
    followSize(padded.frame, padded.doc);
    expect(Number(padded.root.style.zoom)).toBeCloseTo(0.9);
    expect(padded.root.style.overflowX).toBe("");
  });

  it("shows no scroll bar for a single pixel", () => {
    const table = stage({ height: () => 400, width: (zoom) => (zoom === 1 ? 420 : 361) });
    followSize(table.frame, table.doc);
    expect(table.root.style.overflowX).toBe("hidden");
  });

  it("is tall enough for what sticks out of a box with a fixed height", () => {
    const { frame, doc, inner } = stage({ height: () => 300 });
    Object.defineProperty(doc.body, "scrollHeight", { get: () => 340 });
    followSize(frame, doc);
    expect(inner()).toBe(340);
  });
});
