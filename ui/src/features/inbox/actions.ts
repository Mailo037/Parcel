import type { MailRow } from "$lib/api";
import type { MailAction } from "$lib/feature";
import { features } from "$features";
import { box } from "./box.svelte";

/** What the other features can do with mail. A function, because the list of features is not there yet when this file loads. */
export const mailActions = (): MailAction[] => features.flatMap((feature) => feature.mailActions ?? []);

/** Every action that makes sense for some of these mails, together with those mails. */
export const actionsFor = (chosen: readonly MailRow[]): { action: MailAction; mails: MailRow[] }[] =>
  mailActions()
    .map((action) => ({ action, mails: chosen.filter(action.fits) }))
    .filter(({ mails }) => mails.length > 0);

/** Their shortcuts, for the mail that a shortcut means. */
export const actionKeys = (): Record<string, () => void> =>
  Object.fromEntries(
    mailActions().flatMap((action) => {
      const act = () => {
        const mail = box.aimed;
        if (mail && action.fits(mail)) action.act([mail], null);
      };
      return action.key ? [[action.key, act]] : [];
    }),
  );
