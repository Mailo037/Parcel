import { host, type MailEvent } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";

/** The list already shows the mails as they were again. Without a word that would look like a mistake of Parcel. */
export function tellRefusals(): void {
  host().listen((event) => {
    if (event.kind !== "feature" || event.name !== "mail") return;
    const news = event.data as MailEvent;
    const mailbox = news.kind === "refused" ? mailboxes.get(news.account) : undefined;
    if (mailbox) notices.say(t("mail.refused", { name: mailbox.name }));
  });
}
