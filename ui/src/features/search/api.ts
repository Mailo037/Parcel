import { call, type MailPage, type SearchMail } from "$lib/api";

export const searchMail = (params: SearchMail) => call<MailPage>("mail.search", params);
