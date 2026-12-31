import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { curve, ease, lasts, SPRINGS, type SpringName } from "./elastic";

const names = Object.keys(SPRINGS) as SpringName[];
const tokens = readFileSync("ui/src/styles/tokens.css", "utf8");

/** How far a spring goes over its goal at most. */
const over = (name: SpringName) => Math.max(...Array.from({ length: 101 }, (_, at) => ease(name)(at / 100))) - 1;

it("has the same springs in the styles", () => {
  for (const name of names) expect(tokens).toContain(`--${name}: ${lasts(name)}ms ${curve(name)};`);
});

it("starts at the start and ends at the goal, without a jump", () => {
  for (const name of names) {
    expect(ease(name)(0)).toBeCloseTo(0);
    expect(ease(name)(1)).toBe(1);
    expect(Math.abs(ease(name)(0.999) - 1)).toBeLessThan(0.005);
  }
});

it("lets small things swing more than big ones, and whole pages not at all", () => {
  expect(over("glide")).toBeLessThanOrEqual(0);
  expect(over("spring")).toBeGreaterThan(0.05);
  expect(over("spring")).toBeLessThan(0.09);
  expect(over("bounce")).toBeGreaterThan(0.12);
  expect(over("bounce")).toBeLessThan(0.18);
  // Nobody should wait for the end of a movement.
  for (const name of names) expect(lasts(name)).toBeLessThan(600);
});
