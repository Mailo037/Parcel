import { describe, expect, it } from "vitest";
import { findWords } from "./text";

const marked = (text: string, words: string[]) =>
  findWords(text, words)
    .map(([start, end]) => text.slice(start, end))
    .join("|");

describe("findWords", () => {
  it("ignores capitals and accents", () => {
    expect(marked("Rechnung für März", ["MARZ", "rech"])).toBe("Rech|März");
  });

  it("finds a word in the middle and every time", () => {
    expect(marked("Ana and Ian", ["an"])).toBe("An|an|an");
    expect(marked("Zoë and zoe", ["zoe"])).toBe("Zoë|zoe");
  });

  it("joins places that overlap", () => {
    expect(findWords("abcdef", ["abc", "cde"])).toEqual([[0, 5]]);
  });

  it("keeps whole letters outside of the Latin alphabet", () => {
    expect(marked("東京から京都へ 😀 ok", ["京都", "ok"])).toBe("京都|ok");
    expect(marked("e\u0301te\u0301", ["ete"])).toBe("e\u0301te\u0301");
  });

  it("finds nothing in nothing", () => {
    expect(findWords("text", [])).toEqual([]);
    expect(findWords("text", [""])).toEqual([]);
    expect(findWords("", ["a"])).toEqual([]);
  });
});
