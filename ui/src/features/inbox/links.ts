export interface Piece {
  text: string;
  /** Set for web and mail addresses. */
  href?: string;
}

// The limits keep the search fast on long lines without spaces.
const FIND =
  /(?<![\p{L}\p{N}])(?:https?:\/\/|www\.)[^\s<>"]+|[^\s<>()[\]{}",;:@]{1,64}@[\p{L}\p{N}][\p{L}\p{N}.-]{0,250}\.[\p{L}\p{N}]{2,}/giu;
/** These turn the reading direction around, so that a link could look like another one. */
const TURNS = /[\u202a-\u202e\u2066-\u2069]/;
const PAIRS: Record<string, string> = { ")": "(", "]": "[", "}": "{" };

/** Marks at the end belong to the sentence. A closing bracket stays when it was opened inside the address. */
function trimmed(address: string): string {
  let text = address;
  for (;;) {
    const last = text.at(-1);
    if (last === undefined) return text;
    const open = PAIRS[last];
    const loose = open ? text.split(last).length > text.split(open).length : /[.,;:!?'*_~»”’…。，、）]/u.test(last);
    if (!loose) return text;
    text = text.slice(0, -1);
  }
}

/** Cuts a text into plain words and addresses that can be opened. */
export function linked(text: string): Piece[] {
  const pieces: Piece[] = [];
  let at = 0;
  for (const match of text.matchAll(FIND)) {
    const found = trimmed(match[0]);
    const web = /^(https?:\/\/|www\.)/i.test(found);
    if (TURNS.test(found) || !/[\p{L}\p{N}]/u.test(found.replace(/^(https?:\/\/|www\.)/i, ""))) continue;
    if (match.index > at) pieces.push({ text: text.slice(at, match.index) });
    pieces.push({ text: found, href: web ? (/^www\./i.test(found) ? `https://${found}` : found) : `mailto:${found}` });
    at = match.index + found.length;
  }
  if (at < text.length) pieces.push({ text: text.slice(at) });
  return pieces;
}
