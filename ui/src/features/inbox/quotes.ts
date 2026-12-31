/** One paragraph of an earlier mail. `depth` 1 is the last mail, 2 the one before it. */
export interface Quoted {
  depth: number;
  text: string;
}
export type Part = { kind: "text"; paragraphs: string[] } | { kind: "quote"; paragraphs: Quoted[]; folded: boolean };

/** Up to this length a quote with an answer below it stays open, because the answer needs it. */
const ANSWERED = 400;

/** Folding only helps when something else is left to read. */
export const foldsAway = (length: number, answeredBelow: boolean, alone: boolean): boolean =>
  !alone && (!answeredBelow || length > ANSWERED);

const MARK = /^ ?((?:> ?)+)/;
const paragraphs = (lines: string[]): string[] =>
  lines
    .join("\n")
    .replace(/^\n+/, "")
    .trimEnd()
    .split(/\n{2,}/)
    .filter((part) => part.trim());

/** "On 3 January, Jonas wrote:" in any language: up to three lines right above a quote, a colon at the end, and a date or an address. */
function cutIntro(lines: string[]): string {
  let end = lines.length;
  while (end > 0 && !lines[end - 1]!.trim() && lines.length - end < 2) end -= 1;
  if (!/[:：]\s*$/.test(lines[end - 1] ?? "")) return "";
  let start = end - 1;
  while (start > 0 && end - start < 3 && lines[start - 1]!.trim()) start -= 1;
  // A longer paragraph above is the mail itself.
  if (start > 0 && lines[start - 1]!.trim()) return "";
  const intro = lines.slice(start, end).join("\n");
  if (!/[\d@]/.test(intro)) return "";
  lines.length = start;
  return intro;
}

function unquoted(lines: string[]): Quoted[] {
  const result: Quoted[] = [];
  let open = false;
  for (const line of lines) {
    const marks = MARK.exec(line)?.[1] ?? "";
    const depth = Math.max(1, marks.split(">").length - 1);
    const text = line.slice(MARK.exec(line)?.[0].length ?? 0);
    const last = result.at(-1);
    if (!text.trim()) open = false;
    else if (open && last?.depth === depth) last.text += `\n${text}`;
    else {
      result.push({ depth, text });
      open = true;
    }
  }
  return result;
}

/** Longer than what somebody writes without a new paragraph. */
export const LONG_TEXT = 10_000;
/** The last line break in reach, or else the last space, or else just the length. */
const BLOCK = /[^]{1,4000}(?:\n|$)|[^]{1,4000}\s|[^]{1,4000}/gu;

/** Browsers look through a whole paragraph again for every line of it. In blocks of this size that takes no time, in a book it takes minutes. */
export const cut = (text: string): string[] => text.match(BLOCK) ?? [];

/** More paragraphs or links than this belong to a list for machines. */
export const MANY = 5_000;

/** Splits a plain mail into what is new and what is quoted with ">" from earlier mails. */
export function parts(text: string): Part[] {
  const blocks: { quote: boolean; lines: string[] }[] = [];
  for (const line of text.replace(/\r\n?/g, "\n").split("\n")) {
    const quote = MARK.test(line);
    const last = blocks.at(-1);
    if (last?.quote === quote) last.lines.push(line);
    // An empty line between two quotes does not end them.
    else if (quote && blocks.length > 1 && !last!.lines.some((entry) => entry.trim())) {
      blocks.pop();
      blocks.at(-1)!.lines.push("", line);
    } else blocks.push({ quote, lines: [line] });
  }

  const found = blocks.map(({ quote, lines }, index): Part => {
    if (!quote) {
      // The line that introduces a quote moves into it. The quote reads it from here.
      return { kind: "text", paragraphs: lines.some((line) => line.trim()) ? lines : [] };
    }
    const before = blocks[index - 1];
    const intro = before && !before.quote ? cutIntro(before.lines) : "";
    const inside = unquoted(lines);
    return { kind: "quote", paragraphs: intro ? [{ depth: 1, text: intro }, ...inside] : inside, folded: false };
  });
  const filled = found
    .map((part) => (part.kind === "text" ? { ...part, paragraphs: paragraphs(part.paragraphs) } : part))
    .filter((part) => part.paragraphs.length > 0);

  if (filled.reduce((sum, part) => sum + part.paragraphs.length, 0) > MANY) return [{ kind: "text", paragraphs: [text.trim()] }];

  const alone = !filled.some((part) => part.kind === "text");
  filled.forEach((part, index) => {
    if (part.kind !== "quote") return;
    const length = part.paragraphs.reduce((sum, paragraph) => sum + paragraph.text.length, 0);
    part.folded = foldsAway(length, index < filled.length - 1, alone);
  });
  return filled;
}
