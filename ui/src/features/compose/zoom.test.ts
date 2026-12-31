import { describe, expect, it } from "vitest";
import { MAX, MIN, Zoom } from "./zoom.svelte";

describe("zoom", () => {
  it("stays between the smallest and the largest size", () => {
    const zoom = new Zoom();
    zoom.in();
    expect([zoom.scale, zoom.gliding]).toEqual([2, true]);
    for (let step = 0; step < 6; step++) zoom.in();
    expect(zoom.scale).toBe(MAX);
    zoom.to(0.1);
    expect([zoom.scale, zoom.gliding]).toEqual([MIN, false]);
  });

  it("starts whole again", () => {
    const zoom = new Zoom();
    zoom.to(3);
    zoom.x = 40;
    zoom.reset();
    expect([zoom.scale, zoom.x, zoom.y]).toEqual([1, 0, 0]);
  });
});
