import { describe, expect, it } from "vitest";
import { arrangeTexts, buildDoc, foldQuotes, hasOwnColours, holdPlaces, paperFor, type Look, withPictures } from "./mailDoc";

const look: Look = { paper: "card", dark: false, pictures: false, size: 16 };
const parse = (html: string) => new DOMParser().parseFromString(html, "text/html");
const policy = (doc: Document) => doc.querySelector('meta[http-equiv="Content-Security-Policy"]')!.getAttribute("content")!;

describe("the document of the frame", () => {
  it("starts with a policy that allows nothing but styles and built-in pictures", () => {
    const doc = parse(buildDoc("<p>Hi</p>", look));
    expect(doc.head.firstElementChild?.getAttribute("http-equiv")).toBe("Content-Security-Policy");
    const rules = policy(doc)
      .split(";")
      .map((rule) => rule.trim());
    expect(rules).toEqual([
      "default-src 'none'",
      "img-src data:",
      "style-src 'unsafe-inline'",
      "script-src 'none'",
      "base-uri 'none'",
      "form-action 'none'",
      "frame-src 'none'",
    ]);
  });

  it("brings no script of its own in any look", () => {
    for (const paper of ["open", "card", "turned"] as const)
      for (const pictures of [true, false]) {
        const doc = parse(buildDoc("<p>Hi</p>", { ...look, paper, pictures }));
        expect(doc.scripts).toHaveLength(0);
        expect(doc.documentElement.outerHTML).not.toMatch(/\son[a-z]+=|javascript:/i);
        expect(policy(doc)).toContain("script-src 'none'");
      }
  });

  it("allows pictures from the web only when they were asked for", () => {
    const html = '<img alt="a > b" data-remote-src="http://p.example/a.png" width="10"><p>data-remote-src="https://p.example/b"</p>';
    const before = parse(buildDoc(html, look));
    expect(policy(before)).not.toContain("https:");
    expect(before.querySelector("img")!.hasAttribute("src")).toBe(false);
    const after = parse(buildDoc(html, { ...look, pictures: true }));
    expect(policy(after)).toContain("img-src data: https:;");
    expect(after.querySelector("img")!.getAttribute("src")).toBe("https://p.example/a.png");
    expect(after.querySelector("p")!.textContent).toBe('data-remote-src="https://p.example/b"');
  });

  it("replaces a stand-in picture and never lets another address in", () => {
    expect(withPictures('<img src="data:image/gif;base64,AA" data-remote-src="https://p.example/a">')).toBe(
      '<img src="https://p.example/a">',
    );
    for (const html of [
      '<img data-remote-src="javascript:alert(1)">',
      '<img data-remote-src="file:///a">',
      '<a title="<img data-remote-src=&quot;https://p.example&quot;>">x</a>',
      '<img src="data:image/gif;base64,AA">',
      '<td data-remote-background="javascript:alert(1)">',
      "<td data-remote-background=\"https://p.example/a');color:red;x:url('\">",
      '<td data-remote-background="https://p.example/a&#39;);color:red">',
    ])
      expect(withPictures(html)).toBe(html);
  });

  it("puts a picture behind its cell", () => {
    expect(withPictures('<td data-remote-background="http://p.example/a.png?a=1&amp;b=$&amp;">')).toBe(
      "<td style=\"background-image:url('https://p.example/a.png?a=1&amp;b=$&amp;')\">",
    );
    expect(withPictures('<td data-remote-background="https://p.example/a" style="padding:4px" align="left">')).toBe(
      '<td style="background-image:url(\'https://p.example/a\');padding:4px" align="left">',
    );
  });
});

describe("dark and light mail", () => {
  it.each([
    ["<p>Hi</p>", false],
    ['<p style="color:#000000;font-size:11pt">Hi</p>', false],
    ['<div style="color: rgb(34, 34, 34); background-color: #ffffff">Hi</div>', false],
    ['<font color="black">Hi</font>', false],
    ['<p>style="color:red"</p>', false],
    ['<p style="color:#c00000">Hi</p>', true],
    ['<p style="color:#1f497d">Hi</p>', true],
    ['<p style="color:#ffffff">Hi</p>', true],
    ['<td bgcolor="#eef1ea">Hi</td>', true],
    ['<td data-remote-background="https://p.example/a">Hi</td>', true],
    ['<div style="background:#222 none">Hi</div>', true],
    ['<div style="background: linear-gradient(red, blue)">Hi</div>', true],
  ])("%s has own colours: %s", (html, own) => expect(hasOwnColours(html)).toBe(own));

  it("darkens only mail without own colours, until somebody turns it around", () => {
    expect(paperFor(false, true, false)).toEqual({ paper: "open", dark: true });
    expect(paperFor(false, true, true)).toEqual({ paper: "card", dark: false });
    expect(paperFor(true, true, false)).toEqual({ paper: "card", dark: false });
    expect(paperFor(true, true, true)).toEqual({ paper: "turned", dark: false });
    expect(paperFor(true, false, true)).toEqual({ paper: "card", dark: false });
  });
});

describe("earlier mails in HTML", () => {
  const folded = (html: string) => {
    const doc = parse(html);
    foldQuotes(doc, "Show earlier mail");
    return doc;
  };

  it("puts the outer quote behind one button and leaves the text in it alone", () => {
    const doc = folded('<p>Yes</p><div class="parcel-quote"><p>One</p><div class="parcel-quote"><p>Two</p></div></div>');
    expect(doc.querySelectorAll("details")).toHaveLength(1);
    expect(doc.querySelector("details")!.open).toBe(false);
    expect(doc.querySelector("summary")!.getAttribute("aria-label")).toBe("Show earlier mail");
    expect(doc.querySelector("details > .parcel-quote")!.textContent).toBe("OneTwo");
  });

  it("does not hide a mail that is only a quote, nor a short question with an answer", () => {
    expect(folded('<div> <div class="parcel-quote">Forwarded</div></div>').querySelector("details")).toBeNull();
    expect(folded('<div class="parcel-quote">Friday?</div><p>Yes</p>').querySelector("details")).toBeNull();
    expect(folded(`<div class="parcel-quote">${"word ".repeat(120)}</div><p>Yes</p>`).querySelector("details")).not.toBeNull();
  });

  it("counts a picture as something to see", () => {
    const doc = folded('<img alt="" src="data:image/png;base64,AA"><div class="parcel-quote">Old</div>');
    expect(doc.querySelector("details")).not.toBeNull();
  });
});

describe("the words of a mail", () => {
  const arranged = (html: string) => {
    const doc = parse(html);
    arrangeTexts(doc);
    return doc;
  };
  const address = `https://x.example/${"a".repeat(200)}`;

  it("keeps the words in the cells of a table whole, but may cut a web address", () => {
    const css = parse(buildDoc("", look)).querySelector("style")!.textContent;
    expect(css).toMatch(/body\{[^}]*overflow-wrap:anywhere/);
    expect(css).toContain("td,th{overflow-wrap:break-word}.parcel-long{overflow-wrap:anywhere!important;");
    const doc = arranged(`<p>${address}</p><table><tr><td>1,520.36</td><td>Outstanding</td><td><p>${address}</p></td></tr></table>`);
    expect([...doc.querySelectorAll(".parcel-long")]).toEqual([doc.querySelector("td:last-child")]);
  });

  it("does not take a sentence without spaces for a long word", () => {
    const chinese = "上午九点到十二点由李明值班，下午一点到六点由王芳值班，晚上请关好门窗。";
    const thai = "กรุณาส่งเอกสารทั้งหมดภายในวันศุกร์นี้ก่อนเวลาห้าโมงเย็น";
    const doc = arranged(`<table><tr><td>${chinese}</td><td>${thai}</td></tr></table>`);
    expect(doc.querySelector(".parcel-long")).toBeNull();
  });

  it("reads in the direction of the first letter, but not of a part with its own direction", () => {
    expect(arranged("<p>12:30</p><p>שלום</p><p>Hello</p>").body.dir).toBe("rtl");
    expect(arranged('<p dir="rtl">שלום</p><p>Hello</p>').body.dir).toBe("ltr");
    expect(arranged("<p>12:30</p>").body.hasAttribute("dir")).toBe(false);
  });

  it("draws nothing before that, because `dir=auto` and endless paragraphs take minutes", () => {
    const html = buildDoc("<p>Hi</p>", look);
    expect(html).toContain("html:not([data-seen])>body{display:none}");
    expect(html).not.toContain('dir="auto"');
  });

  it("cuts only endless texts into blocks, and loses nothing", () => {
    const text = "word ".repeat(50_000);
    const doc = arranged(`<style>${"a{color:red}".repeat(3000)}</style><p>${text}</p><p>${"word ".repeat(2000)}</p>`);
    const [long, normal] = doc.querySelectorAll("p");
    expect(long!.textContent).toBe(text);
    expect(long!.children.length).toBeGreaterThan(50);
    expect(normal!.children).toHaveLength(0);
    expect(doc.querySelector("style")!.children).toHaveLength(0);
  });

  it("stays fast on a mail that wants to freeze the window", () => {
    const start = performance.now();
    foldQuotes(parse(`<p>x</p>${'<div class="parcel-quote"></div>'.repeat(20_000)}`), "");
    arranged(`<p>${"a".repeat(1_000_000)}</p><p>${"ab ".repeat(300_000)}</p>`);
    for (const piece of ["&lt;a ", '<a b="', "<a b ", "<a", " ", "&quot;"]) {
      hasOwnColours(`<p title="x">${piece.repeat(200_000)}`);
      withPictures(`<p title="x">${piece.repeat(200_000)}`);
    }
    expect(performance.now() - start).toBeLessThan(15_000);
  }, 60_000);
});

describe("pictures that are not loaded", () => {
  const held = (html: string) => {
    const doc = new DOMParser().parseFromString(html, "text/html");
    holdPlaces(doc);
    return doc;
  };

  it("keeps their size and shows their words as text, not as markup", () => {
    const doc = held('<img alt="<b>Lake</b>" width="600" height="280" data-remote-src="https://pictures.x.example/a.jpg">');
    const place = doc.querySelector<HTMLElement>(".parcel-picture")!;
    expect(doc.querySelector("img, b")).toBeNull();
    expect(place.textContent).toBe("<b>Lake</b>");
    expect([place.style.width, place.style.height]).toEqual(["600px", "280px"]);
  });

  it("shows nothing for counting pixels and keeps built-in pictures", () => {
    const doc = held(
      '<img width="1" height="1" data-remote-src="https://x.example/open.gif"><img src="data:image/png;base64,AAAA" alt="Logo"><img data-remote-src="https://x.example/b.gif">',
    );
    expect(doc.querySelectorAll("img")).toHaveLength(1);
    expect(doc.body.textContent).toBe("");
    expect(doc.querySelector<HTMLElement>(".parcel-picture")!.style.display).toBe("none");
  });

  it("prefers the style of the picture over its attributes", () => {
    const place = held(
      '<img alt="A" width="600" height="280" style="width:100%;height:auto;display:block" data-remote-src="https://x.example/a">',
    );
    const { style } = place.querySelector<HTMLElement>(".parcel-picture")!;
    expect([style.width, style.height, style.display]).toEqual(["100%", "280px", "flex"]);
  });
});
