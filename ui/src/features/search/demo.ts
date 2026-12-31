import type { MailPage, SearchMail } from "$lib/api";
import type { Demo } from "$lib/api/demo";
import { mails } from "$features/inbox/demo";
import { accounts } from "$features/mailboxes/demo";
import { terms } from "./search.svelte";

const plain = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export const demo: Demo = {
  calls: {
    "mail.search": ({ words, account, unread_only, starred_only, with_files, cursor, limit = 60 }: SearchMail): MailPage => {
      const wanted = terms(words).map(plain);
      const found = mails
        .filter((mail) => mail.folder !== "bin" && accounts.some(({ id }) => id === mail.account))
        .filter((mail) => (!account || mail.account === account) && (!unread_only || mail.unread))
        .filter((mail) => (!starred_only || mail.starred) && (!with_files || mail.has_files))
        .filter((mail) => {
          const people = [mail.from, ...mail.to].map((person) => `${person.name} ${person.address}`);
          const all = plain([...people, mail.subject, mail.snippet, mail.body.text, ...mail.files.map((file) => file.name)].join(" "));
          return wanted.length > 0 && wanted.every((word) => all.includes(word));
        })
        .sort((a, b) => b.date - a.date || b.id - a.id);
      const from = Number(cursor ?? 0);
      const next = from + limit < found.length ? String(from + limit) : undefined;
      const rows = found
        .slice(from, from + limit)
        .map(({ cc: _cc, bcc: _bcc, reply_to: _reply, body: _body, files: _files, ...row }) => row);
      return { mails: rows, next };
    },
  },
};
