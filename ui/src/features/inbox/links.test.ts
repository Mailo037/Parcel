import { describe, expect, it } from "vitest";
import { linked } from "./links";

const links = (text: string) => linked(text).flatMap((piece) => piece.href ?? []);

describe("links in plain text", () => {
  it.each([
    ["see https://x.example/a?b=1&c=2.", "https://x.example/a?b=1&c=2"],
    ["(https://x.example/wiki/Oak_(tree))", "https://x.example/wiki/Oak_(tree)"],
    ["https://x.example/a), then", "https://x.example/a"],
    ["<https://x.example/>", "https://x.example/"],
    ["www.x.example!", "https://www.x.example"],
    ["Write to Me.You+list@mail.x.example, please", "mailto:Me.You+list@mail.x.example"],
    ["im Büro: jörg@müller.example.", "mailto:jörg@müller.example"],
    ["见 https://x.example/a。", "https://x.example/a"],
  ])("%s", (text, href) => expect(links(text)).toEqual([href]));

  it.each(["javascript:alert(1)", "file:///etc/hosts", "http://", "a@b", "me@", "12:30", "https://x.example/\u202egnp.exe"])(
    "leaves %j alone",
    (text) => expect(links(text)).toEqual([]),
  );

  it("loses no letter of the text", () => {
    const text = "One https://x.example, two www.y.example. Three: a@z.example!\nEnd";
    expect(
      linked(text)
        .map((piece) => piece.text)
        .join(""),
    ).toBe(text);
  });

  it("stays fast on a long line without spaces", () => {
    const start = performance.now();
    linked("a".repeat(200_000) + "@");
    linked("a.".repeat(100_000));
    linked("https://a" + ")".repeat(1_000_000));
    linked("https://a" + "(".repeat(500_000) + ")".repeat(500_000) + ".");
    expect(performance.now() - start).toBeLessThan(1500);
  });
});
