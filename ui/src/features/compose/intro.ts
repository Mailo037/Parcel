import type { OriginalMail } from "$lib/api";
import { longDate, t } from "$lib/i18n";
import { personName, personText } from "./people";

/** The lines above the original mail, in the language of the person who writes. */
export function introOf({ how, from, to, subject, date }: OriginalMail): string {
  if (how !== "forward") return t("compose.intro_reply", { date: longDate(date), name: personName(from) });
  return t("compose.intro_forward", {
    from: personText(from),
    date: longDate(date),
    subject: subject || t("list.no_subject"),
    to: to.map(personText).join(", ") || t("list.no_recipient"),
  });
}
