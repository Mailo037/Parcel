import type { Outbox, Person, Planned, Unanswered } from "$lib/api";
import { dayDistance, dayName, t, time } from "$lib/i18n";
import { errorText } from "$lib/state/notices.svelte";
import { whenInText } from "./times";

/** A row of the folder. Planned mail and mail without a reply are counted apart, so the key tells them apart. */
export type Entry = { kind: "planned"; key: string; mail: Planned } | { kind: "unanswered"; key: string; mail: Unanswered };

/** Its place in a day. With another time it goes from there and is drawn anew where it belongs. */
export const spot = ({ kind, key, mail }: Entry): string => (kind === "planned" ? `${key} ${mail.send_at}` : key);

export interface Group {
  label: string;
  entries: Entry[];
}

/** These do not leave until the person does something. */
export const needsYou = (mail: Planned): boolean => mail.state.kind === "failed" || mail.state.kind === "paused";

/** What needs the person comes first, then what nobody answered, then the days in the order of leaving. */
export function grouped({ planned, unanswered }: Outbox, now = Date.now()): Group[] {
  const groups: Group[] = [];
  const add = (label: string, entry: Entry) => {
    const last = groups.at(-1);
    if (last?.label === label) last.entries.push(entry);
    else groups.push({ label, entries: [entry] });
  };
  const asEntry = (mail: Planned): Entry => ({ kind: "planned", key: `planned-${mail.id}`, mail });
  for (const mail of planned) if (needsYou(mail)) add(t("schedule.needs_you"), asEntry(mail));
  for (const mail of unanswered) add(t("schedule.no_reply"), { kind: "unanswered", key: `unanswered-${mail.id}`, mail });
  for (const mail of planned) if (!needsYou(mail)) add(dayName(mail.send_at, now), asEntry(mail));
  return groups;
}

export const names = (people: Person[]): string =>
  people.map((person) => person.name || person.address).join(", ") || t("list.no_recipient");

/** So many people are shown before somebody asks for all of them. */
export const FEW = 3;

/** "Ana Kovač, Jonas Weber, Priya Raman and 11 more" */
function fewNames(people: Person[]): string {
  const shown = names(people.slice(0, FEW));
  return people.length > FEW ? t("schedule.and_more", { people: shown, n: people.length - FEW }) : shown;
}

/** With the addresses, for Cc and Bcc that have one line each: "Ana Kovač (ana@kovac.example)". */
export const addressed = (people: Person[]): string =>
  people.map((person) => (person.name ? `${person.name} (${person.address})` : person.address)).join(", ");

/** Below the name of a day the time is enough. The other groups have mail from many days. */
export function rowTime(entry: Entry, now = Date.now()): string {
  if (entry.kind === "planned" && !needsYou(entry.mail)) return time(entry.mail.send_at);
  const at = entry.kind === "planned" ? entry.mail.send_at : entry.mail.sent_at;
  return dayDistance(at, now) === 0 ? time(at) : dayName(at, now);
}

/** What is going on with a planned mail, in a few words. Empty when it just waits. */
function stateText({ state }: Planned, now: number): string {
  switch (state.kind) {
    case "waiting":
      return "";
    case "sending":
      return t("schedule.sending");
    case "retrying":
      return t("schedule.next_try", { when: whenInText(state.next, now) });
    case "paused":
      return t("schedule.paused");
    case "failed":
      return errorText(state);
  }
}

/** The last line of a row: what is going on, or the first words of the mail. */
export const rowNote = (entry: Entry, now = Date.now()): string =>
  entry.kind === "unanswered"
    ? t("schedule.sent", { when: whenInText(entry.mail.sent_at, now) })
    : stateText(entry.mail, now) || entry.mail.snippet;

/** What a screen reader says for the whole row. */
export const rowLabel = (entry: Entry, now = Date.now()): string => {
  const { mail } = entry;
  const news =
    entry.kind === "planned"
      ? stateText(entry.mail, now) || t("schedule.leaves", { when: whenInText(entry.mail.send_at, now) })
      : rowNote(entry, now);
  return [t("list.to", { name: fewNames(mail.to) }), mail.subject || t("list.no_subject"), news].join(", ");
};

/** The row wears a sign, also in the compact view that has no room for the words. */
export const troubled = (entry: Entry): boolean =>
  entry.kind === "planned" && (entry.mail.state.kind === "failed" || entry.mail.state.kind === "retrying");
export const failed = (entry: Entry): boolean => entry.kind === "planned" && entry.mail.state.kind === "failed";
