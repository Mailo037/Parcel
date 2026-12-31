import { ICONS } from "$lib/ui/icons";
import { type Direction, directionOf } from "./direction";
import { cut, foldsAway, LONG_TEXT } from "./quotes";

/**
 * What a mail lies on. `open` is the panel itself, for mail without own colours. `card` is white paper.
 * `turned` is the card with its light and dark exchanged.
 */
export type Paper = "open" | "card" | "turned";
export interface Look {
  paper: Paper;
  dark: boolean;
  /** The person asked for the pictures from the web. */
  pictures: boolean;
}

// The frame has its own document and cannot see the tokens. The same values as --ink and --accent.
const INK = { light: "#0d1c3e", dark: "#e4ecfc" };
const LINK = { light: "#2350c8", dark: "#82abff" };

const TAG = /<[a-z][a-z0-9]*((?:\s+[a-z-]+(?:="[^"]*")?)*)\s*\/?>/gi;
const ATTRIBUTE = /\s([a-z-]+)="([^"]*)"/gi;

/** Red, green and blue of a written colour. Null for anything that is not plain hex or rgb(). */
function channels(colour: string): number[] | null {
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(colour)?.[1];
  if (hex) return (hex.length === 3 ? [...hex].map((digit) => digit + digit) : hex.match(/../g)!).map((pair) => parseInt(pair, 16));
  const rgb = /^rgb\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)\s*\)$/i.exec(colour);
  return rgb ? rgb.slice(1).map(Number) : null;
}
/** Black or a very dark grey, as mail programs write it although nobody picked a colour. */
function isInk(colour: string): boolean {
  if (/^(black|windowtext|inherit|initial|unset|currentcolor|auto)$/i.test(colour)) return true;
  const rgb = channels(colour);
  return rgb !== null && Math.max(...rgb) <= 0x44 && Math.max(...rgb) - Math.min(...rgb) <= 0x10;
}
function isWhite(colour: string): boolean {
  if (/^(white|window|transparent|none|inherit|initial|unset|)$/i.test(colour)) return true;
  const rgb = channels(colour);
  return rgb !== null && Math.min(...rgb) >= 0xfa;
}

/** Whether somebody designed this mail. Black on white does not count, most mail programs write that by themselves. */
export function hasOwnColours(html: string): boolean {
  for (const [, attributes = ""] of html.matchAll(TAG)) {
    for (const [, name = "", value = ""] of attributes.matchAll(ATTRIBUTE)) {
      const attribute = name.toLowerCase();
      if (attribute === "bgcolor" && !isWhite(value.trim())) return true;
      if (attribute === "color" && !isInk(value.trim())) return true;
      if (attribute === "data-remote-background") return true;
      if (attribute !== "style") continue;
      for (const rule of value.split(";")) {
        const property = rule.slice(0, rule.indexOf(":")).trim().toLowerCase();
        const setting = rule
          .slice(rule.indexOf(":") + 1)
          .replace(/!important/i, "")
          .trim();
        if (property === "color" && !isInk(setting)) return true;
        if ((property === "background" || property === "background-color") && !isWhite(setting)) return true;
        if (property === "background-image" && !/^(none|initial)$/i.test(setting)) return true;
      }
    }
  }
  return false;
}

/** `other` means that the person turned this mail around in the mail menu. */
export function paperFor(own: boolean, dark: boolean, other: boolean): Pick<Look, "paper" | "dark"> {
  if (!dark) return { paper: own ? "card" : "open", dark: false };
  if (own) return { paper: other ? "turned" : "card", dark: false };
  return other ? { paper: "card", dark: false } : { paper: "open", dark: true };
}

/** The engine writes these addresses so that they cannot end the `url()`. Anything else stays unloaded. */
const BACKGROUND = /\sdata-remote-background="https?:((?:&amp;|[^"'()\\&])*)"/i;

/** Gives the pictures their address back. Only whole tags are touched, a text that looks like one stays a text. */
export const withPictures = (html: string): string =>
  html.replace(TAG, (tag) => {
    if (/^<img\s/i.test(tag) && /\sdata-remote-src="https?:/i.test(tag))
      tag = tag.replace(/\ssrc="[^"]*"/i, "").replace(/\sdata-remote-src="https?:/i, ' src="https:');
    const address = BACKGROUND.exec(tag)?.[1];
    if (address === undefined) return tag;
    const rule = `background-image:url('https:${address}')`;
    tag = tag.replace(BACKGROUND, "");
    return /\sstyle="/i.test(tag)
      ? tag.replace(/\sstyle="/i, () => ` style="${rule};`)
      : tag.replace(/^<[a-z0-9]+/i, (start) => `${start} style="${rule}"`);
  });

/**
 * The document of the frame. `html` was cleaned by the engine and goes in as it is.
 * The policy stands first, because it only counts for what comes after it.
 */
export function buildDoc(html: string, { paper, dark, pictures }: Look): string {
  const policy = [
    "default-src 'none'",
    `img-src data:${pictures ? " https:" : ""}`,
    "style-src 'unsafe-inline'",
    "script-src 'none'",
    "base-uri 'none'",
    "form-action 'none'",
    "frame-src 'none'",
  ].join("; ");
  const tone = dark ? "dark" : "light";
  const css = [
    // Heights that depend on the frame would let it grow forever.
    "html,body{height:auto!important;min-height:0!important;max-height:none!important}",
    "html{overflow-x:auto;overflow-y:hidden;-webkit-text-size-adjust:100%;text-size-adjust:100%}",
    // HtmlFrame sets the size, for mail that does not set its own. It changes with the view, and the mail does not load again for that.
    `body{margin:0;display:flow-root;overflow-wrap:anywhere;font:var(--size,16px)/1.6 "Segoe UI",system-ui,sans-serif;color:${INK[tone]}}`,
    `:root{color-scheme:${tone}}a{color:${LINK[tone]}}`,
    // Nothing is drawn before HtmlFrame went through the mail. Otherwise the browser would begin with texts that are not cut yet.
    "html:not([data-seen])>body{display:none}",
    "img{max-width:100%}pre{white-space:pre-wrap}body>:first-child,body>:first-child>:first-child{margin-top:0}",
    "blockquote{margin:0;margin-inline-start:12px}",
    // Columns stay as wide as their longest word. A table that is too wide then gets smaller as a whole, see HtmlFrame.
    "td,th{overflow-wrap:break-word}.parcel-long{overflow-wrap:anywhere!important;min-width:8em}",
    // Otherwise a wide table inside sticks out to the left, where nobody can scroll.
    "[dir=rtl]{min-width:min-content}",
    // Many templates forget that the padding comes on top.
    '[style^="width:100%"],[style*=";width:100%"]{box-sizing:border-box}',
    '.parcel-picture{box-sizing:border-box;max-width:100%;max-height:120px;overflow:hidden;align-items:center;justify-content:center;padding:8px;font:13px/1.4 "Segoe UI",system-ui,sans-serif;text-align:center;background:rgba(127,150,190,.18);border-radius:8px}',
    // The same button as for plain mail, see .fold in inbox.css.
    `details>summary{display:grid;place-items:center;width:44px;height:28px;margin:12px 0;border-radius:8px;cursor:pointer;list-style:none;background:rgba(127,150,190,.22)}`,
    `summary::-webkit-details-marker{display:none}summary:focus-visible{outline:2px solid ${LINK[tone]};outline-offset:2px}`,
    // The dots rise one after the other and fall back, also when the mouse only passes by. On a touch screen they jump when the mail unfolds.
    // No script runs in here, so this is plain CSS.
    "@media(prefers-reduced-motion:no-preference) and (hover:hover){summary path{transition:transform 320ms cubic-bezier(.3,1.8,.5,1)}summary:is(:hover,:focus-visible) path{transform:translateY(-3px);transition-delay:40ms}summary:is(:hover,:focus-visible) path:nth-child(2){transition-delay:100ms}summary:is(:hover,:focus-visible) path:nth-child(3){transition-delay:160ms}}",
    "@media(prefers-reduced-motion:no-preference) and (hover:none){[open]>summary path{animation:hop 480ms cubic-bezier(.3,1.5,.5,1)}[open]>summary path:nth-child(2){animation-delay:80ms}[open]>summary path:nth-child(3){animation-delay:160ms}}@keyframes hop{35%{transform:translateY(-3.8px)}}",
    "summary svg{width:20px;height:20px;overflow:visible;fill:currentColor}@media(pointer:coarse){details>summary{width:56px;height:44px}}",
    paper === "open"
      ? `body *{color:inherit!important;background-color:transparent!important}a,a *{color:${LINK[tone]}!important}summary{background:rgba(127,150,190,.22)!important}`
      : "html{background:#fff}body{padding:16px max(16px,var(--side,0px))}html[data-full] body{padding:0}",
    paper === "turned" ? 'img,[style*="url("],[background]{filter:invert(1) hue-rotate(180deg)}' : "",
  ].join("");
  return (
    `<!doctype html><html><head><meta http-equiv="Content-Security-Policy" content="${policy}">` +
    `<meta http-equiv="x-dns-prefetch-control" content="off"><meta name="referrer" content="no-referrer">` +
    `<style>${css}</style></head><body>${pictures ? withPictures(html) : html}</body></html>`
  );
}

// `instanceof` would compare with the classes of this window, not with those of the frame.
const hasContent = (node: Node): boolean => {
  if ((node.textContent ?? "").trim() !== "") return true;
  return node.nodeType === Node.ELEMENT_NODE && ((node as Element).matches("img") || (node as Element).querySelector("img") !== null);
};

/** Whether something stands after this element, inside the mail. */
function followed(element: Element): boolean {
  for (let node: Node = element; node !== element.ownerDocument.body; node = node.parentNode!)
    for (let next = node.nextSibling; next; next = next.nextSibling) if (hasContent(next)) return true;
  return false;
}

/** Puts earlier mails behind a small button. `details` works without a script, so it works in every engine. */
export function foldQuotes(doc: Document, label: string): void {
  // Empty ones are left out here. With thousands of them, looking for what follows would never end.
  const quotes = [...doc.querySelectorAll("div.parcel-quote")].filter(
    (quote) => !quote.parentElement?.closest("div.parcel-quote") && hasContent(quote),
  );
  const length = (nodes: Element[]) => nodes.reduce((sum, node) => sum + (node.textContent ?? "").replace(/\s+/g, "").length, 0);
  const picture = [...doc.images].some((image) => !image.closest("div.parcel-quote"));
  const alone = !picture && length([doc.body]) === length(quotes);
  for (const quote of quotes) {
    if (!foldsAway(length([quote]), followed(quote), alone)) continue;
    const fold = doc.createElement("details");
    const button = doc.createElement("summary");
    button.title = label;
    button.setAttribute("aria-label", label);
    const icon = doc.createElementNS("http://www.w3.org/2000/svg", "svg");
    icon.setAttribute("viewBox", "0 0 24 24");
    icon.setAttribute("aria-hidden", "true");
    // One path for each dot, so that they can jump one after the other.
    for (const d of ICONS.more.f.split(/(?=M)/)) {
      const dot = doc.createElementNS("http://www.w3.org/2000/svg", "path");
      dot.setAttribute("d", d);
      icon.append(dot);
    }
    button.append(icon);
    quote.replaceWith(fold);
    fold.append(button, quote);
  }
}

/**
 * Pictures that are not loaded keep their place and say what they show. The browser would draw its sign for a broken picture.
 * Loading them builds a new document from the same mail, so nothing has to be put back.
 */
export function holdPlaces(doc: Document): void {
  for (const image of doc.querySelectorAll<HTMLImageElement>("img[data-remote-src]")) {
    const place = doc.createElement("span");
    place.setAttribute("style", image.getAttribute("style") ?? "");
    const { style } = place;
    style.display = style.display === "none" ? "none" : style.display === "block" ? "flex" : "inline-flex";
    for (const side of ["width", "height"] as const) {
      const [, number, percent] = /^\s*(\d+)\s*(%?)/.exec(image.getAttribute(side) ?? "") ?? [];
      if (number && (!style[side] || style[side] === "auto") && !(percent && side === "height")) style[side] = number + (percent || "px");
    }
    // Counting pixels and spacers are no pictures.
    if (![style.width, style.height].some((length) => /^(\d|1[0-6])(\.\d+)?px$/.test(length))) {
      place.className = "parcel-picture";
      place.textContent = image.alt;
      if (!image.alt.trim() && !style.height) style.display = "none";
    }
    image.replaceWith(place);
  }
}

/** Longer than words of any language, but web addresses are. Some scripts have no spaces, and a line may break anywhere. */
const LONG_WORD = new RegExp(
  `[^\\s${["Han", "Hiragana", "Katakana", "Hangul", "Thai", "Lao", "Khmer", "Myanmar"].map((name) => `\\p{scx=${name}}`).join("")}]{30}`,
  "u",
);

/**
 * Goes through the words of the mail once. The first letter says in which direction it reads.
 * Cells with a very long word may cut it, or one address would shrink the whole mail.
 * Very long texts are cut into blocks, see `cut`.
 */
export function arrangeTexts(doc: Document): void {
  const long: Text[] = [];
  let direction: Direction | undefined;
  const texts = doc.createTreeWalker(doc.body, NodeFilter.SHOW_TEXT);
  while (texts.nextNode()) {
    const text = texts.currentNode as Text;
    if (text.parentElement!.localName === "style") continue;
    if (!direction && !text.parentElement!.closest("[dir]")) direction = directionOf(text.data);
    if (LONG_WORD.test(text.data)) text.parentElement!.closest("td,th")?.classList.add("parcel-long");
    if (text.length > LONG_TEXT) long.push(text);
  }
  if (direction) doc.body.dir = direction;
  for (const text of long) {
    const blocks = cut(text.data).map((piece) => {
      const block = doc.createElement("span");
      block.style.display = "block";
      block.append(piece);
      return block;
    });
    text.replaceWith(...blocks);
  }
}

/** The colour that a mail paints up to the edge. Empty for a pattern or a half see-through colour, null when there is a margin around it. */
export function edgeOf(doc: Document): string | null {
  const styleOf = (element: Element) => doc.defaultView!.getComputedStyle(element);
  const room = doc.body.getBoundingClientRect().width * 0.85;
  let element: Element | undefined = doc.body;
  for (let depth = 0; depth < 6; depth += 1) {
    // Many newsletters begin with hidden words for the preview in the list.
    element = [...element.children].find((child) => styleOf(child).display !== "none");
    if (!element || element.getBoundingClientRect().width < room) return null;
    const { backgroundColor, backgroundImage } = styleOf(element);
    if (backgroundImage !== "none") return "";
    if (!/^(transparent|rgba\(\d+, \d+, \d+, 0\)|rgb\(255, 255, 255\))$/.test(backgroundColor))
      return backgroundColor.startsWith("rgb(") ? backgroundColor : "";
  }
  return null;
}
