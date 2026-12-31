import {
  CallError,
  type AttachFile,
  type ClosedDraft,
  type Draft,
  type DraftFile,
  type DraftFileContent,
  type FolderRole,
  type Mail,
  type OpenDraft,
  type Person,
  type RenameFile,
  type SaveDraft,
  type StartDraft,
  type UploadPiece,
} from "$lib/api";
import type { Demo } from "$lib/api/demo";
import { changed, mails } from "$features/inbox/demo";
import { accounts } from "$features/mailboxes/demo";
import { drafts } from "$features/schedule/samples";

/** What a draft looked like at the start. Closing one that is still the same throws it away. */
const starts = new Map<number, string>();
/** The mail in the drafts folder that belongs to a draft. It is only there while the draft is closed. */
const copies = new Map<number, Mail>();
let last = 1000;

const own = () => accounts.map((account) => account.address);
/** Own samples know their recipients by name only. */
const known = (person: Person): Person => ({
  ...person,
  address: person.address || (mails.find((mail) => mail.from.name === person.name)?.from.address ?? ""),
});
const people = (): Person[] => {
  const all = [...mails].sort((a, b) => b.date - a.date).flatMap((mail) => [mail.from, ...mail.to, ...mail.cc]);
  return all.filter(
    (person, index) =>
      person.address && !own().includes(person.address) && all.findIndex((other) => other.address === person.address) === index,
  );
};

function find(id: number): Draft {
  const draft = drafts.get(id);
  if (!draft) throw new CallError({ code: "not_found" });
  return draft;
}

function findMail(id: number): Mail {
  const mail = mails.find((entry) => entry.id === id);
  if (!mail) throw new CallError({ code: "not_found" });
  return mail;
}

const content = ({ original_intro: _intro, original: _original, ...rest }: Draft) => JSON.stringify(rest);
const attached = (mail: Mail): DraftFile[] => mail.files.map(({ name, mime, size, kind }) => ({ id: ++last, name, mime, size, kind }));

function store(draft: Draft): Draft {
  drafts.set(draft.id, draft);
  return draft;
}

function toMail(draft: Draft, folder: FolderRole): Mail {
  const account = accounts.find((entry) => entry.id === draft.account) ?? accounts[0]!;
  return {
    id: copies.get(draft.id)?.id ?? ++last,
    account: account.id,
    folder,
    from: { name: account.sender_name, address: account.address },
    to: draft.to,
    cc: draft.cc,
    bcc: draft.bcc,
    reply_to: [],
    outgoing: true,
    subject: draft.subject,
    snippet: draft.text.trim().split("\n").find(Boolean) ?? "",
    date: Date.now(),
    unread: false,
    starred: false,
    answered: false,
    has_files: draft.files.length > 0,
    body: { text: draft.text, remote_images: false },
    files: draft.files.map((file, part) => ({ ...file, part })),
  };
}

/** A draft that is open or planned is not in the drafts folder. */
export function takeOut(id: number): void {
  const mail = copies.get(id);
  if (!mail || !mails.includes(mail)) return;
  changed([mail.id]);
  mails.splice(mails.indexOf(mail), 1);
}

/** For the demo of `schedule`, which keeps the time of a mail and nothing else. */
export const getStored = (id: number): Draft | undefined => drafts.get(id);

export function removeStored(id: number): void {
  takeOut(id);
  drafts.delete(id);
}

export function addSent(draft: Draft): void {
  const mail = { ...toMail(draft, "sent"), id: ++last };
  mails.push(mail);
  changed([mail.id]);
}

function answered({ answer, ...start }: StartDraft): Partial<Draft> {
  if (!answer) return { to: start.to, subject: start.subject };
  const mail = findMail(answer.mail);
  const forward = answer.how === "forward";
  const asked = mail.outgoing ? mail.to.map(known) : mail.reply_to.length > 0 ? mail.reply_to : [mail.from];
  const taken = [...own(), ...asked.map((person) => person.address)];
  const word = forward ? "Fwd: " : "Re: ";
  return {
    to: forward ? [] : asked,
    cc: answer.how === "reply_all" ? [...mail.to, ...mail.cc].filter((person) => !taken.includes(person.address)) : [],
    subject: mail.subject.startsWith(word) ? mail.subject : word + mail.subject,
    files: forward ? attached(mail) : [],
    original: { how: answer.how, from: mail.from, to: mail.to.map(known), subject: mail.subject, date: mail.date, text: mail.body.text },
  };
}

export const demo: Demo = {
  calls: {
    "compose.start": (start: StartDraft): Draft => {
      const source = start.answer && findMail(start.answer.mail);
      const { to = [], cc = [], subject = "", files, original } = answered(start);
      const more = (start.files ?? []).flatMap(({ mail, part }) => attached(findMail(mail)).filter((_, index) => index === part));
      const account = start.account ?? source?.account ?? accounts[0]!.id;
      const draft = store({ id: ++last, account, to, cc, bcc: [], subject, text: "", files: [...(files ?? []), ...more], original });
      starts.set(draft.id, content(draft));
      return draft;
    },
    "compose.open": ({ mail: id }: OpenDraft): Draft => {
      const mail = findMail(id);
      const [stored] = [...copies].find(([, copy]) => copy === mail) ?? [];
      const { account, to, cc, subject, body, files } = mail;
      const draft = find(
        stored ??
          store({
            id: ++last,
            account,
            to: to.map(known),
            cc,
            bcc: [],
            subject,
            text: body.text,
            files: files.map((file) => ({ ...file, id: ++last })),
          }).id,
      );
      copies.set(draft.id, mail);
      takeOut(draft.id);
      return draft;
    },
    "compose.get": ({ id }: { id: number }): Draft => {
      const draft = find(id);
      takeOut(id);
      return draft;
    },
    "compose.save": ({ id, ...now }: SaveDraft) => {
      const { files, original } = find(id);
      drafts.set(id, { id, ...now, files, original });
    },
    "compose.close": ({ id }: { id: number }): ClosedDraft => {
      const draft = find(id);
      if (!copies.has(id) && content(draft) === starts.get(id)) {
        drafts.delete(id);
        return { kept: false };
      }
      const mail = toMail(draft, "drafts");
      copies.set(id, mail);
      mails.push(mail);
      changed([mail.id]);
      return { kept: true };
    },
    "compose.attach": ({ id, name, mime, size }: AttachFile): DraftFile => {
      const file: DraftFile = { id: ++last, name, mime, size, kind: mime.startsWith("image/") ? "image" : "document" };
      find(id).files.push(file);
      return file;
    },
    // Slow enough to see how a file arrives.
    "compose.upload": ({ data }: UploadPiece) => new Promise<void>((done) => setTimeout(done, 60 + data.length / 5000)),
    "compose.detach": ({ file }: { file: number }) => {
      for (const draft of drafts.values()) draft.files = draft.files.filter((entry) => entry.id !== file);
    },
    "compose.rename": ({ file, name }: RenameFile) => {
      for (const draft of drafts.values()) for (const entry of draft.files) if (entry.id === file) entry.name = name;
    },
    // The demo keeps no content, so every picture is the same landscape.
    "compose.read": ({ file }: { file: number }): DraftFileContent => {
      const found = [...drafts.values()].flatMap((draft) => draft.files).find((entry) => entry.id === file);
      if (found?.kind !== "image") return { mime: "text/plain", data: btoa("Shelf: 180 x 40 cm, oak, two brackets.\n") };
      const svg =
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200"><rect width="320" height="200" fill="#9cc8e8"/><circle cx="250" cy="50" r="22" fill="#fff6d0"/><path d="M0 200 110 80l70 70 50-40 90 90z" fill="#3c7a5a"/></svg>';
      return { mime: "image/svg+xml", data: btoa(svg) };
    },
    "compose.people": ({ words }: { words: string }): Person[] =>
      people().filter(({ name, address }) =>
        words
          .toLowerCase()
          .split(/\s+/)
          .every((word) => `${name} ${address}`.toLowerCase().includes(word)),
      ),
  },
};
