import type { MailRow } from "$lib/api";
import { dayDistance, dayName, shortDate, t, time } from "$lib/i18n";

export interface Group {
  label: string;
  rows: MailRow[];
}

/** Today, Yesterday, Earlier. The rows arrive newest first. */
export function grouped(rows: readonly MailRow[], now = Date.now()): Group[] {
  const groups: Group[] = [];
  for (const row of rows) {
    const distance = dayDistance(row.date, now);
    // A wrong clock can put a mail into the future. It still belongs to the newest ones.
    const label = distance >= -1 ? dayName(Math.min(row.date, now), now) : t("list.earlier");
    const last = groups.at(-1);
    if (last?.label === label) last.rows.push(row);
    else groups.push({ label, rows: [row] });
  }
  return groups;
}

export const rowTime = (row: MailRow, now = Date.now()): string =>
  dayDistance(row.date, now) >= -1 ? time(row.date) : shortDate(row.date, now);

/** Received mail shows who wrote it, own mail shows who gets it. */
export function rowName(row: MailRow): string {
  if (!row.outgoing) return row.from.name || row.from.address;
  const names = row.to.map((person) => person.name || person.address).join(", ");
  return names ? t("list.to", { name: names }) : t("list.no_recipient");
}

/** Everything a row shows with colours, signs and places, for people who do not see it. */
export const rowLabel = (row: MailRow): string =>
  [
    row.unread && t("list.is_unread"),
    rowName(row),
    row.subject || t("list.no_subject"),
    rowTime(row),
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
