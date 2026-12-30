import { describe, expect, it } from "vitest";
import { parts } from "./quotes";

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
