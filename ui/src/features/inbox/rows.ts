import type { MailRow, View } from "$lib/api";
import { dayDistance, dayName, shortDate, t, time } from "$lib/i18n";

export interface Group {
  label: string;
  rows: MailRow[];
}

/** It comes back later. Until then `folder` still says where it lies, but it is missing there. */
export const waits = (mail: Pick<MailRow, "snoozed">): boolean => mail.snoozed !== undefined;
export const inInbox = (mail: MailRow): boolean => mail.folder === "inbox" && !waits(mail);
/** It was snoozed and stands on top of the inbox again, although it is old. */
export const cameBack = (mail: MailRow, view?: View): boolean => view === "inbox" && mail.back !== undefined;

/** The time at which a mail stands in a list. Anywhere else, and without a list, that is its own date. */
export function standsAt(mail: MailRow, view?: View): number {
  if (view === "snoozed") return mail.snoozed ?? mail.date;
  return cameBack(mail, view) ? mail.back! : mail.date;
}

/** Its place in a list. Snoozed mail that gets another time goes from there and is drawn anew where it belongs. */
export const spot = (mail: MailRow, view?: View): string => `${mail.id} ${standsAt(mail, view)}`;

/** Sorts a list as the engine does: the newest first, but of the snoozed mail the one that comes back next. */
export function inOrder(view?: View): (a: MailRow, b: MailRow) => number {
  const way = view === "snoozed" ? -1 : 1;
  return (a, b) => way * (standsAt(b, view) - standsAt(a, view) || b.id - a.id);
}

function dayOf(at: number, view: View | undefined, now: number): string {
  // The engine can be a moment late. What should be back by now belongs to today.
  if (view === "snoozed") return dayName(Math.max(at, now), now);
  // A wrong clock can put a mail into the future. It still belongs to the newest ones.
  return dayDistance(at, now) >= -1 ? dayName(Math.min(at, now), now) : t("list.earlier");
}

/** Today, Yesterday, Earlier, or the days when snoozed mail comes back. The rows arrive in the order of their list. */
export function grouped(rows: readonly MailRow[], view?: View, now = Date.now()): Group[] {
  const groups: Group[] = [];
  for (const row of rows) {
    const label = dayOf(standsAt(row, view), view, now);
    const last = groups.at(-1);
    if (last?.label === label) last.rows.push(row);
    else groups.push({ label, rows: [row] });
  }
  return groups;
}

/** Below the name of a day the time is enough. "Earlier" has mail from many days. */
export function rowTime(row: MailRow, view?: View, now = Date.now()): string {
  const at = standsAt(row, view);
  return view === "snoozed" || dayDistance(at, now) >= -1 ? time(at) : shortDate(at, now);
}

/** Received mail shows who wrote it, own mail shows who gets it. */
export function rowName(row: MailRow): string {
  if (!row.outgoing) return row.from.name || row.from.address;
  const names = row.to.map((person) => person.name || person.address).join(", ");
  return names ? t("list.to", { name: names }) : t("list.no_recipient");
}

/** Everything a row shows with colours, signs and places, for people who do not see it. */
export const rowLabel = (row: MailRow, view?: View, now = Date.now()): string =>
  [
    row.unread && t("list.is_unread"),
    rowName(row),
    row.subject || t("list.no_subject"),
    rowTime(row, view, now),
    cameBack(row, view) && t("list.came_back"),
    row.starred && t("folder.starred"),
    row.has_files && t("list.has_files"),
  ]
    .filter(Boolean)
    .join(", ");

/** The name behind the initials, without "To". */
export const faceName = (row: MailRow): string => {
  const person = row.outgoing ? row.to[0] : row.from;
  return person?.name || person?.address || "";
};
