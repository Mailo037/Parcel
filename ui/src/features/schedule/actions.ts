import { resume, write } from "$features/compose";
import type { Planned, Unanswered } from "$lib/api";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import type { MenuGroups } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";
import { dismissReminder, pauseMail, planMail, remindAt, removePlanned } from "./api";
import { needsYou, type Entry } from "./groups";
import { outbox } from "./outbox.svelte";
import { quickChoices, whenInText } from "./times";
import { when } from "./when.svelte";

const safely = (work: Promise<unknown>): void => void work.catch((error: unknown) => notices.fail(error));

/** Does something to a mail and says so, with a way back. */
async function change(work: Promise<unknown>, text: string, undo: () => Promise<unknown>): Promise<void> {
  await work;
  notices.say(text, () => safely(undo().then(() => outbox.reload())));
  await outbox.reload();
}

/**
 * Plans a mail for its old time again. When it waited for the person, or its time is over by now,
 * it must not leave by itself: then it comes back paused.
 */
async function restore(mail: Planned): Promise<void> {
  const over = mail.send_at <= Date.now();
  await planMail(mail.id, over ? null : mail.send_at);
  if (over || needsYou(mail)) await pauseMail(mail.id);
}

export const rowOf = (key: string): HTMLElement | null => document.querySelector(`[data-key="${key}"] .hit`);

export function edit(mail: Planned): void {
  safely(pauseMail(mail.id).then(() => resume(mail.id, mail.send_at > Date.now() ? mail.send_at : null)));
}

export function sendNow(mail: Planned): void {
  const mailbox = mailboxes.get(mail.account)?.name ?? "";
  safely(change(planMail(mail.id, null), t("schedule.sent_from", { mailbox }), () => restore(mail)));
}

export function changeTime(mail: Planned, anchor: HTMLElement | null = rowOf(`planned-${mail.id}`)): void {
  when.ask(anchor, {
    mode: "move",
    at: mail.send_at,
    answer: (at) => {
      if (at === null) sendNow(mail);
      else safely(change(planMail(mail.id, at), t("schedule.leaves", { when: whenInText(at) }), () => restore(mail)));
    },
  });
}

export function remove(mail: Planned): void {
  notices.ask({
    title: t("schedule.delete_title"),
    text: t("schedule.delete_text", { subject: mail.subject || t("list.no_subject") }),
    yes: t("common.delete"),
    act: () => safely(change(removePlanned(mail.id), t("schedule.deleted"), () => restore(mail))),
  });
}

export function writeAgain(mail: Unanswered): void {
  const subject = /^re:/i.test(mail.subject) ? mail.subject : `Re: ${mail.subject}`;
  write({ account: mail.account, to: mail.to, subject, follows: mail.message_id });
}

export function remindTomorrow(mail: Unanswered): void {
  const { at } = quickChoices().find((choice) => choice.id === "tomorrow")!;
  safely(change(remindAt(mail.id, at), t("schedule.reminds", { when: whenInText(at) }), () => remindAt(mail.id, mail.due_at)));
}

export function stopWaiting(mail: Unanswered): void {
  safely(change(dismissReminder(mail.id), t("schedule.stopped_waiting"), () => remindAt(mail.id, mail.due_at)));
}

/** Right click, long press and the three dots show these. */
export function menuOf(entry: Entry): MenuGroups {
  if (entry.kind === "unanswered") {
    const { mail } = entry;
    return [
      [
        { text: t("schedule.write_again"), icon: "pen", act: () => writeAgain(mail) },
        { text: t("schedule.remind_tomorrow"), icon: "bell", act: () => remindTomorrow(mail) },
        { text: t("schedule.stop_waiting"), icon: "check", act: () => stopWaiting(mail) },
      ],
    ];
  }
  const { mail } = entry;
  return [
    [
      { text: t("schedule.edit"), icon: "pen", act: () => edit(mail) },
      { text: t("schedule.change_time"), icon: "clock", act: () => changeTime(mail) },
      mail.state.kind === "failed"
        ? { text: t("common.try_again"), icon: "refresh", act: () => sendNow(mail) }
        : { text: t("schedule.send_now"), icon: "send", act: () => sendNow(mail) },
    ],
    [{ text: t("common.delete"), icon: "bin", danger: true, act: () => remove(mail) }],
  ];
}
