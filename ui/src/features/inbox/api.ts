import { call, type FolderRole, type ListMail, type Mail, type MailPage, type View } from "$lib/api";

export const listMail = (params: ListMail) => call<MailPage>("mail.list", params);
export const getMail = (id: number) => call<Mail>("mail.get", { id });
export const markMail = (ids: number[], change: { unread?: boolean; starred?: boolean }) => call<null>("mail.mark", { ids, ...change });
export const moveMail = (ids: number[], to: FolderRole) => call<null>("mail.move", { ids, to });
/** Out of sight until then. Without a time it is where it was before. */
export const snoozeMail = (ids: number[], until?: number) => call<null>("mail.snooze", { ids, until });
export const eraseMail = (ids: number[]) => call<null>("mail.erase", { ids });
export const readAll = (view: View, account?: string) => call<number[]>("mail.read_all", { view, account });
export const emptyView = (view: View, account?: string) => call<null>("mail.empty", { view, account });
export const refreshMail = (account?: string) => call<null>("mail.refresh", { account });
