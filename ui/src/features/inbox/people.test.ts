import { describe, expect, it } from "vitest";
import { names, recipients } from "./people";

const people = (count: number) => Array.from({ length: count }, (_, index) => ({ name: `P${index}`, address: `p${index}@x.example` }));

describe("the people who got a mail", () => {
  it("shows a few of them all, copies included", () => {
    const { first, rest } = recipients({ to: people(3), cc: [{ name: "", address: "boss@x.example" }] });
    expect(names(first)).toBe("P0, P1, P2, boss@x.example");
    expect(rest).toEqual([]);
  });

  it("holds back the rest of a long list, without losing anybody", () => {
    const { first, rest } = recipients({ to: people(80), cc: people(1) });
    expect(first).toHaveLength(3);
    expect(rest).toHaveLength(78);
  });
});
