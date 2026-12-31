import type { Mail, Person } from "$lib/api";

const FEW = 3;

/** Everybody who got the mail: the first ones, and the rest that waits behind a button. */
export function recipients({ to, cc }: Pick<Mail, "to" | "cc">): { first: Person[]; rest: Person[] } {
  const all = [...to, ...cc];
  // A button in the place of a single person would save nothing.
  const cut = all.length > FEW + 1 ? FEW : all.length;
  return { first: all.slice(0, cut), rest: all.slice(cut) };
}

export const names = (people: Person[]): string => people.map((person) => person.name || person.address).join(", ");
