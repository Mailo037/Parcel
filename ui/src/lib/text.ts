/** Up to two capitals for a name or an address: "Kiln & Co." gives KC, "tomas@x.example" gives T. */
export function initials(name: string): string {
  const words = name.split(/[\s&@.,_-]+/u).filter((word) => /^[\p{L}\p{N}]/u.test(word));
  const picked = name.includes("@") ? words.slice(0, 1) : words.slice(0, 2);
  return picked.map((word) => Array.from(word)[0]!.toLocaleUpperCase()).join("") || "?";
}

/** Splits an address so that a line break falls behind the @. */
export function splitAddress(address: string): [string, string] {
  const at = address.lastIndexOf("@") + 1;
  return [address.slice(0, at), address.slice(at)];
}

/** One letter as a search sees it: small, and without its accents. */
const plain = (letter: string): string => letter.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/**
 * Where the words are in a text, for marking them: start and end of each place, in order and without overlaps.
 * Capitals and accents do not count, as in the search of the engine.
 */
export function findWords(text: string, words: readonly string[]): [number, number][] {
  // Where each letter of the plain text began in the real one.
  let flat = "";
  const starts: number[] = [];
  let at = 0;
  for (const letter of text) {
    const simple = plain(letter);
    for (let i = 0; i < simple.length; i += 1) starts.push(at);
    flat += simple;
    at += letter.length;
  }
  starts.push(text.length);
  const found: [number, number][] = [];
  for (const word of words.map((word) => [...word].map(plain).join("")).filter(Boolean)) {
    for (let from = flat.indexOf(word); from >= 0; from = flat.indexOf(word, from + word.length)) {
      // A letter ends where the next one begins, so its accents stay with it.
      found.push([starts[from]!, starts[from + word.length]!]);
    }
  }
  found.sort((a, b) => a[0] - b[0]);
  const joined: [number, number][] = [];
  for (const [start, end] of found) {
    const last = joined.at(-1);
    if (last && start <= last[1]) last[1] = Math.max(last[1], end);
    else joined.push([start, end]);
  }
  return joined;
}
