import {
  CallError,
  type FolderRole,
  type ListMail,
  type Mail,
  type MailPage,
  type MailRow,
  type MarkMail,
  type MoveMail,
  type View,
  type ViewCount,
} from "$lib/api";
import { emit, type Demo } from "$lib/api/demo";
import { accounts, onLoaded, samples } from "$features/mailboxes/demo";
import { inInbox, inOrder, waits } from "./rows";
import { LATE, SAMPLES, type SampleMail } from "./samples";

const VIEWS: View[] = ["inbox", "starred", "snoozed", "drafts", "sent", "archive", "spam", "bin"];
const IMAGE = /\.(png|jpe?g|gif|webp)$/i;

export function when(days: number, clock: string): number {
  const [hour = 0, minute = 0] = clock.split(":").map(Number);
  const now = new Date();
  const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour, minute).getTime();
  // Today's samples must not lie in the future, however early the demo is opened, and they keep their order.
  return days === 0 ? Math.min(date, now.getTime() - (24 * 60 - hour * 60 - minute) * 1000) : date;
}

export const mails: Mail[] = SAMPLES.map(toMail);

export function toMail(sample: SampleMail, index: number): Mail {
  const own = samples.find((account) => account.id === sample.account)!;
  const me = { name: own.sender_name, address: own.address };
  const other = { name: sample.name, address: sample.address };
  const lines = sample.text.split("\n\n");
  return {
    id: index + 1,
    account: own.id,
    folder: sample.folder,
    from: sample.outgoing ? me : other,
    to: [sample.outgoing ? other : me],
    outgoing: sample.outgoing,
    subject: sample.subject,
    snippet: (lines[0]!.length < 30 && lines[1]) || lines[0]!,
    date: when(sample.days, sample.time),
    unread: sample.unread,
    starred: sample.starred,
    answered: false,
    has_files: sample.files.length > 0,
    code: sample.code,
    cc: [],
    bcc: [],
    reply_to: [],
    body: { text: sample.text, html: sample.html, remote_images: sample.html?.includes("data-remote-src") ?? false },
    files: sample.files.map((file, part) => ({
      part,
      name: file.name,
      size: file.size,
      mime: IMAGE.test(file.name) ? "image/jpeg" : "application/pdf",
      kind: IMAGE.test(file.name) ? "image" : "document",
    })),
  };
}

if (new URLSearchParams(location.search).has("code"))
  setTimeout(() => {
    const mail = { ...toMail(LATE, mails.length), id: Math.max(...mails.map(({ id }) => id)) + 1, date: Date.now() };
    mails.push(mail);
    changed([mail.id]);
    emit({ kind: "mail_arrived", account: mail.account, ids: [mail.id] });
  }, 1500);

/** A mailbox that was just connected gets two mails of its own. */
onLoaded.push((account) => {
  const me = { name: account.sender_name, address: account.address };
  const first = mails.filter((mail) => ["home", "club"].includes(mail.account) && inInbox(mail)).slice(0, 2);
  for (const mail of first)
    mails.push({ ...structuredClone(mail), id: Math.max(...mails.map(({ id }) => id)) + 1, account: account.id, to: [me], unread: true });
  changed(mails.map((mail) => mail.id));
});

function has(mail: Mail, view: View): boolean {
  if (view === "starred") return mail.starred && mail.folder !== "bin" && mail.folder !== "spam";
  return view === "snoozed" ? waits(mail) : mail.folder === view && !waits(mail);
}
const live = (mail: Mail) => accounts.some((account) => account.id === mail.account);
const row = ({ cc: _cc, bcc: _bcc, reply_to: _reply, body: _body, files: _files, ...rest }: Mail): MailRow => rest;

export function changed(ids: number[]): void {
  for (const account of accounts)
    account.unread = mails.filter((mail) => mail.account === account.id && inInbox(mail) && mail.unread).length;
  for (const account of new Set(mails.filter((mail) => ids.includes(mail.id)).map((mail) => mail.account)))
    emit({ kind: "mail_changed", account });
  emit({ kind: "accounts_changed" });
}
changed([]);

const inView = (view: View, account?: string) =>
  mails.filter((mail) => live(mail) && has(mail, view) && (!account || mail.account === account));

export const demo: Demo = {
  calls: {
    "mail.list": ({ view, account, unread_only, cursor, limit = 60 }: ListMail): MailPage => {
      const all = inView(view, account)
        .filter((mail) => !unread_only || mail.unread)
        .sort(inOrder(view));
      const from = Number(cursor ?? 0);
      const next = from + limit < all.length ? String(from + limit) : undefined;
      return { mails: all.slice(from, from + limit).map(row), next };
    },
    "mail.get": ({ id }: { id: number }): Mail => {
      const mail = mails.find((entry) => entry.id === id);
      if (!mail) throw new CallError({ code: "not_found" });
      return mail;
    },
    "mail.counts": (): ViewCount[] =>
      accounts.flatMap((account) =>
        VIEWS.map((view) => {
          const hits = inView(view, account.id);
          return { view, account: account.id, total: hits.length, unread: hits.filter((mail) => mail.unread).length };
        }),
      ),
    "mail.mark": ({ ids, unread, starred }: MarkMail) => {
      for (const mail of mails.filter((entry) => ids.includes(entry.id))) {
        if (unread !== undefined) mail.unread = unread;
        if (starred !== undefined) mail.starred = starred;
      }
      changed(ids);
    },
    "mail.move": ({ ids, to }: MoveMail) => {
      for (const mail of mails.filter((entry) => ids.includes(entry.id))) {
        mail.folder = to as FolderRole;
        delete mail.snoozed;
      }
      changed(ids);
    },
    "mail.erase": ({ ids }: { ids: number[] }) => {
      for (const id of ids)
        mails.splice(
          mails.findIndex((mail) => mail.id === id),
          1,
        );
      changed([]);
    },
    "mail.read_all": ({ view, account }: { view: View; account?: string }): number[] => {
      const hits = inView(view, account).filter((mail) => mail.unread);
      for (const mail of hits) mail.unread = false;
      const ids = hits.map((mail) => mail.id);
      changed(ids);
      return ids;
    },
    "mail.empty": ({ view, account }: { view: View; account?: string }) => {
      for (const mail of inView(view, account)) mails.splice(mails.indexOf(mail), 1);
      changed([]);
    },
    "mail.refresh": () => new Promise((done) => setTimeout(() => done(null), 1200)),
  },
};
