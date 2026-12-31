import type { MailRow } from "$lib/api";
import { moveMail, snoozeMail } from "./api";
import { waits } from "./rows";

/** One call for all mail that has the same of something, such as its folder. */
function each<T>(
  mails: readonly MailRow[],
  of: (mail: MailRow) => T,
  act: (ids: number[], value: T) => Promise<unknown>,
): Promise<unknown> {
  const idsWith = (value: T) => mails.filter((mail) => of(mail) === value).map((mail) => mail.id);
  return Promise.all([...new Set(mails.map(of))].map((value) => act(idsWith(value), value)));
}

/** Snoozed mail gets its old time again, the rest does not wait any more. When that time is over by now, the mail comes back at once. */
export const restoreTime = (mails: readonly MailRow[]): Promise<unknown> =>
  each(
    mails,
    (mail) => mail.snoozed,
    (ids, until) => (until !== undefined && until <= Date.now() ? moveMail(ids, "inbox") : snoozeMail(ids, until)),
  );

/** Every mail goes back to where it was. Moving ended the waiting, so that comes after it. */
export async function restore(mails: readonly MailRow[]): Promise<void> {
  await each(mails, (mail) => mail.folder, moveMail);
  await restoreTime(mails.filter(waits));
}
