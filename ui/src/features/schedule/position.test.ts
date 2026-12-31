import { expect, it } from "vitest";
import { beside } from "./position";

const size = { width: 548, height: 400 };
const room = { width: 1280, height: 800 };
const anchor = (left: number, top: number) => ({ left, top, right: left + 100, bottom: top + 40 });

it.each([
  ["below, from the start of the anchor", anchor(300, 100), false, 300, 148],
  ["above, when there is no room below", anchor(300, 700), false, 300, 292],
  ["from the end, when there is no room beside", anchor(1100, 100), false, 652, 148],
  ["mirrored for right-to-left", anchor(700, 100), true, 252, 148],
  ["inside, when it fits nowhere", anchor(300, 350), false, 300, 8],
  ["in the middle without an anchor", null, false, 366, 200],
])("goes %s", (_, box, rtl, x, y) => expect(beside(box, size, room, rtl)).toEqual({ x, y }));
