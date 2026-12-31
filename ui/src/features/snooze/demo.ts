import { CallError, type SnoozeMail } from "$lib/api";
import { emit, type Demo } from "$lib/api/demo";
import { changed, mails, toMail, when } from "$features/inbox/demo";
import { waits } from "$features/inbox/rows";
import type { SampleMail } from "$features/inbox/samples";

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

type Snoozed = Pick<SampleMail, "account" | "name" | "address" | "subject" | "days" | "time" | "text"> & { until: number };

/** Later today, however late the demo is opened. */
const today = (clock: string): number => {
  const at = when(1, clock) - 24 * HOUR;
  return at > Date.now() + HOUR ? at : Math.ceil((Date.now() + HOUR) / HOUR) * HOUR;
};

/** Snoozed mail for the demo. Everything in here is invented. */
const SNOOZED: Snoozed[] = [
  {
    account: "private",
    name: "Harbour Insurance",
    address: "policy@harbour-insurance.example",
    subject: "Car insurance: compare before you renew",
    days: -4,
    time: "10:05",
    until: today("17:00"),
    text: "Hello,\n\nyour car insurance renews on 1 February. You can change your cover or cancel until 25 January.\n\nHarbour Insurance",
  },
  {
    account: "home",
    name: "Dr. Okafor’s practice",
    address: "desk@okafor-dental.example",
    subject: "Please confirm your appointment",
    days: -4,
    time: "09:00",
    until: when(1, "13:00"),
    text: "Hello Mara,\n\nyour check-up is on Thursday, 21 January at 15:20. Please reply with yes or no.\n\nDr. Okafor’s practice",
  },
  {
    account: "studio",
    name: "Ines Falk",
    address: "ines@falk-spaces.example",
    subject: "Questions about the studio lease",
    days: -5,
    time: "14:48",
    until: when(2, "10:00"),
    text: "Hi Mara,\n\nbefore I draft the new lease: do you still need the storage room, and should the sign stay above the door?\n\nInes",
  },
];
for (const { until, ...sample } of SNOOZED) {
  const mail = toMail({ ...sample, folder: "inbox", outgoing: false, unread: false, starred: false, files: [] }, mails.length);
  mails.push({ ...mail, snoozed: until });
}
changed([]);

let timer: ReturnType<typeof setTimeout> | undefined;

/** Brings back what is due, unread and on top of the inbox, and waits for the next one. No longer than a minute, because a browser cannot wait for weeks. */
function wake(): void {
  const due = mails.filter((mail) => waits(mail) && mail.snoozed! <= Date.now());
  for (const mail of due) {
    Object.assign(mail, { folder: "inbox", unread: true, back: Date.now() });
    delete mail.snoozed;
  }
  if (due.length > 0) changed(due.map((mail) => mail.id));
  for (const account of new Set(due.map((mail) => mail.account)))
    emit({ kind: "mail_arrived", account, ids: due.filter((mail) => mail.account === account).map((mail) => mail.id) });
  clearTimeout(timer);
  const next = Math.min(...mails.filter(waits).map((mail) => mail.snoozed!));
  timer = setTimeout(wake, Math.min(MINUTE, Math.max(0, next - Date.now())));
}
wake();

/** `?back` brings the first one back right after the start. */
if (new URLSearchParams(location.search).has("back"))
  setTimeout(() => {
    mails.find(waits)!.snoozed = Date.now();
    wake();
  }, 1500);

export const demo: Demo = {
  calls: {
    "mail.snooze": ({ ids, until }: SnoozeMail) => {
      if (until !== undefined && until <= Date.now()) throw new CallError({ code: "bad_request" });
      for (const mail of mails.filter(({ id, folder }) => ids.includes(id) && (folder === "inbox" || folder === "archive"))) {
        if (until === undefined) delete mail.snoozed;
        else mail.snoozed = until;
      }
      changed(ids);
      wake();
    },
  },
};
