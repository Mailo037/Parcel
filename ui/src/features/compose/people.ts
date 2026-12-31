import type { Mail, MailRow, Person } from "$lib/api";

/** Everything between two of these is one person. Also the commas of Arabic, Chinese and Japanese keyboards. */
const PIECE = /(?:"(?:\\.|[^"\\])*"|<[^<>]*>|[^,;\n\r\t،؛，；、])+/g;
/** Some mail programs write the last name first and forget the quotes: Weber, Jonas <jonas@x.example> */
const LAST_NAME_FIRST = /(^|[;\n\r])\s*([^,;<>@"\n\r]+,[^,;<>@"\n\r]+)(?=<[^<>]+>)/g;

const LABEL = "[\\p{L}\\p{N}\\p{M}](?:[\\p{L}\\p{N}\\p{M}-]*[\\p{L}\\p{N}\\p{M}])?";
/** Before the @, hardly any provider takes letters like é. After it they are fine. */
const ADDRESS = new RegExp(`^(?=[!-~]{1,64}@)[^\\s@<>()\\[\\]:;,"\\\\]+@(?:${LABEL}\\.)+(?=..)${LABEL}$`, "u");

/** Only finds what cannot be right, with the same rules as the engine. Whether the mailbox exists is up to its provider. */
export const isAddress = (text: string): boolean => ADDRESS.test(text);

const sameAddress = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** One mailbox has many spellings: Gmail ignores dots and has two domains, many providers ignore everything after a plus. */
function mailboxOf(address: string): string {
  const [, user = address, domain = ""] = /^([^+]*).*@(.*)$/.exec(address.trim().toLowerCase()) ?? [];
  return /^(gmail|googlemail)\.com$/.test(domain) ? `${user.replaceAll(".", "")}@gmail.com` : `${user}@${domain}`;
}

const unquote = (text: string) =>
  text
    .trim()
    .replace(/^(["'])(.*)\1$/, "$2")
    .replace(/\\(.)/g, "$1")
    .trim();

function parsePiece(piece: string): Person[] {
  const [, before, inside] = /^(.*)<([^<>]*)>$/.exec(piece) ?? [];
  if (before !== undefined && inside !== undefined) {
    const name = unquote(before);
    const address = inside.trim();
    if (sameAddress(name, address)) return [{ name: "", address }];
    const words = /^\s*["']/.test(before) ? [] : name.split(/\s+/);
    const first = words.findIndex((word) => !isAddress(word));
    // "eva@x.example Bob <bob@x.example>" are two people.
    if (first > 0) {
      const others = words.slice(0, first).map((word) => ({ name: "", address: word }));
      return [...others, ...parsePiece(`${words.slice(first).join(" ")} <${address}>`)];
    }
    // Nobody may be left out without a word, also not a mistyped "tom@firm", so this has to be corrected.
    if (words.some((word) => /.@./.test(word))) return [{ name: "", address: piece }];
    return [{ name, address }];
  }
  // Only addresses with spaces between them are several people. Any other space is a mistake, and guessing would reach a stranger.
  const words = piece.split(/\s+/);
  const addresses = words.every((word) => word.includes("@")) ? words : [piece];
  return addresses.map((address) => ({ name: "", address: unquote(address) }));
}

/** Reads people from typed or pasted text. Without an address, the text itself becomes the (wrong) address. */
export function parsePeople(text: string): Person[] {
  const pieces = text.replace(LAST_NAME_FIRST, '$1"$2"').match(PIECE) ?? [];
  const people = pieces
    // An address in angle brackets ends a person, also when only a space follows.
    .flatMap((piece) => piece.trim().split(/(?<=<[^<>]*>)\s+/))
    .filter(Boolean)
    .flatMap(parsePiece)
    .filter((person) => person.name || person.address);
  return addPeople([], people);
}

/** Takes the finished people out of a text that somebody is still typing. */
export function takeFinished(text: string): { people: Person[]; rest: string } {
  const quotes = text.split('"').length - 1;
  if (quotes % 2 === 1) return { people: [], rest: text };
  const last = [...text.matchAll(PIECE)].at(-1);
  const unfinished = last !== undefined && last.index + last[0].length === text.length;
  const end = unfinished ? last.index : text.length;
  return { people: parsePeople(text.slice(0, end)), rest: text.slice(end).trimStart() };
}

/** Everybody once, whatever the capitals of the address are. */
export function addPeople(list: readonly Person[], more: readonly Person[]): Person[] {
  const all = [...list];
  for (const person of more) {
    const known = person.address !== "" && all.some((other) => sameAddress(other.address, person.address));
    if (!known) all.push(person);
  }
  return all;
}

export const personName = (person: Person): string => person.name || person.address;

/** The way `parsePeople` reads it again. */
export function personText({ name, address }: Person): string {
  if (!name) return address;
  return `${/[,;<>@"\\،؛，；、]/.test(name) ? `"${name.replace(/["\\]/g, "\\$&")}"` : name} <${address}>`;
}

/** Whether "Reply to all" gets to anybody whom "Reply" leaves out. */
export function reachesMore(mail: MailRow | Mail, own: readonly string[]): boolean {
  const cc = "cc" in mail ? mail.cc : [];
  const asked = "reply_to" in mail ? mail.reply_to.filter((person) => isAddress(person.address)) : [];
  const answered = mail.outgoing ? mail.to : asked.length > 0 ? asked : [mail.from];
  const mine = new Set(own.map(mailboxOf));
  return [...mail.to, ...cc].some(
    ({ address }) => !mine.has(mailboxOf(address)) && !answered.some((person) => sameAddress(person.address, address)),
  );
}
