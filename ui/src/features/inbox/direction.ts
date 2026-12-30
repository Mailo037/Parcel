import type { Piece } from "./links";

export type Direction = "ltr" | "rtl";

const LETTER = /\p{L}/u;
/** Unicode keeps these places for writing that runs from right to left: Hebrew, Arabic and their neighbours. */
const RTL = /[\u0590-\u08ff\ufb1d-\ufdff\ufe70-\ufeff\u{10800}-\u{10fff}\u{1e800}-\u{1efff}]/u;

/**
 * How a text reads, told by its first letter. Undefined without any letter.
 * Not `dir="auto"`: the browser would search the whole text again for everything that is put into it.
 */
export function directionOf(text: string): Direction | undefined {
  const letter = LETTER.exec(text)?.[0];
  if (!letter) return undefined;
  return RTL.test(letter) ? "rtl" : "ltr";
}

/** The same for a paragraph with links. The letters of an address say nothing about the words around it. */
export function direction(pieces: Piece[]): Direction | undefined {
  for (const { text, href } of pieces) {
    const found = href ? undefined : directionOf(text);
    if (found) return found;
  }
  return undefined;
}
