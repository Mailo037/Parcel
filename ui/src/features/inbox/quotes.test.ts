import { describe, expect, it } from "vitest";
import { cut, MANY, parts } from "./quotes";

describe("earlier mails in plain text", () => {
  it("folds what is quoted at the end, together with the line that introduces it", () => {
    const [text, quote] = parts(
      "Fine with me.\n\nJonas\n\nOn Tue 5 Jan, Mara <mara@x.example> wrote:\n> Hi Jonas,\n>\n> how about\n> Friday?\n",
    );
    expect(text).toEqual({ kind: "text", paragraphs: ["Fine with me.", "Jonas"] });
    expect(quote).toEqual({
      kind: "quote",
      folded: true,
      paragraphs: [
        { depth: 1, text: "On Tue 5 Jan, Mara <mara@x.example> wrote:" },
        { depth: 1, text: "Hi Jonas," },
        { depth: 1, text: "how about\nFriday?" },
      ],
    });
  });

  it("knows how deep a line is quoted, however it is written", () => {
    const [, quote] = parts("Yes\n> one\n>> two\n> > two again\n>>> three");
    expect(quote).toMatchObject({
      paragraphs: [
        { depth: 1, text: "one" },
        { depth: 2, text: "two\ntwo again" },
        { depth: 3, text: "three" },
      ],
    });
  });

  it("keeps a short question open when the answer stands below it", () => {
    const found = parts("> Friday or Monday?\n\nMonday.\n\n> And where?\n\nAt the boathouse.");
    expect(found.map((part) => (part.kind === "quote" ? part.folded : "text"))).toEqual([false, "text", false, "text"]);
    const long = parts(`> ${"word ".repeat(100)}\n\nI agree.`);
    expect(long[0]).toMatchObject({ kind: "quote", folded: true });
  });

  it("never folds a mail that is nothing but a quote", () => expect(parts("> forwarded\n> words")).toMatchObject([{ folded: false }]));

  it("does not take the mail itself for an introduction", () => {
    const [text] = parts("The two dates are:\n> 3 January\n> 4 January");
    expect(text).toMatchObject({ paragraphs: ["The two dates are:"] });
    const [long] = parts("one\ntwo\nthree\nfour, at 5:\n> quote");
    expect(long).toMatchObject({ paragraphs: ["one\ntwo\nthree\nfour, at 5:"] });
  });

  it("leaves arrows and empty mails alone", () => {
    expect(parts("a -> b\nx > y")).toMatchObject([{ kind: "text" }]);
    expect(parts("\n\n")).toEqual([]);
  });
});

describe("mails that want to freeze the window", () => {
  it("are taken apart quickly, whatever they repeat", () => {
    const start = performance.now();
    for (const piece of ["a", " ", "\t", "\n", " \n", "\r", "> ", ">", "[", "@", ":", "www.", "x\n\n", "> a\nb\n", "a 1:\n> b\n"]) {
      const text = piece.repeat(1_000_000 / piece.length);
      parts(text);
      parts(`x${text}x`);
      cut(text);
    }
    expect(performance.now() - start).toBeLessThan(20_000);
  }, 60_000);

  it("become one text when they have more paragraphs than anybody reads", () => {
    const text = "> a\nb\n".repeat(MANY);
    expect(parts(text)).toEqual([{ kind: "text", paragraphs: [text.trim()] }]);
    expect(parts("a\n\n".repeat(MANY))[0]!.paragraphs).toHaveLength(MANY);
  });

  it("are cut at the end of a line, or of a word, and lose nothing", () => {
    const lines = `${"word ".repeat(100)}\n`.repeat(50);
    expect(cut(lines).join("")).toBe(lines);
    expect(cut(lines).every((block) => block.endsWith("\n") && block.length <= 4001)).toBe(true);
    const words = "word ".repeat(5000).trim();
    expect(cut(words).join("")).toBe(words);
    expect(
      cut(words)
        .slice(0, -1)
        .every((block) => block.endsWith(" ")),
    ).toBe(true);
    const faces = "😀".repeat(9000);
    expect(cut(faces).map((block) => [...block].length)).toEqual([4000, 4000, 1000]);
    expect(cut("Hello\nthere")).toEqual(["Hello\nthere"]);
  });
});
