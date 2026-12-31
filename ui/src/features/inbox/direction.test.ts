import { describe, expect, it } from "vitest";
import { direction, directionOf } from "./direction";
import { linked } from "./links";

describe("the direction of a paragraph", () => {
  it.each([
    ["Hello שלום", "ltr"],
    ["שלום Hello", "rtl"],
    ["(2) 12:30 – مرحبا", "rtl"],
    ["1. Привет", "ltr"],
    ["𞤀𞤣𞤤𞤢𞤥", "rtl"],
    ["12:30 :-)", undefined],
    ["", undefined],
  ])("%j reads %s", (text, wanted) => expect(directionOf(text)).toBe(wanted));

  it("does not listen to the letters of an address", () => {
    expect(direction(linked("https://x.example/a מאחורי קישור"))).toBe("rtl");
    expect(direction(linked("me@x.example, שלום"))).toBe("rtl");
    expect(direction(linked("https://x.example/a"))).toBeUndefined();
  });
});
