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
const MARK = /[.,;:!?'*_~»”’…。，、）]/u;

/** Marks at the end belong to the sentence. A closing bracket stays when it was opened inside the address. */
function trimmed(address: string): string {
  // Counted once, because a line can hold very many of them.
  const count = new Map<string, number>();
  for (const letter of address) if (/[()[\]{}]/.test(letter)) count.set(letter, (count.get(letter) ?? 0) + 1);
  const many = (letter: string) => count.get(letter) ?? 0;
  let end = address.length;
  for (; end > 0; end -= 1) {
    const last = address[end - 1]!;
    const open = PAIRS[last];
    if (!(open ? many(last) > many(open) : MARK.test(last))) break;
    if (open) count.set(last, many(last) - 1);
  }
  return address.slice(0, end);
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
