import {
  CallError,
  type Draft,
  type ListOutbox,
  type Outbox,
  type Planned,
  type PlanMail,
  type RemindAt,
  type ScheduleEvent,
} from "$lib/api";
import { emit, type Demo } from "$lib/api/demo";
import { addSent, getStored, removeStored, takeOut } from "$features/compose/demo";
import { TIMES, TROUBLE, UNANSWERED } from "./samples";

/** A mail that is sent right away waits this long, so that "Undo" works. */
const UNDO_TIME = 22_000;
const TICK = 1000;
const trouble = new URLSearchParams(location.search).has("trouble");

/** `hidden` mail leaves right away and is not in the list. */
type Waiting = Planned & { hidden: boolean };

const planned = new Map<number, Waiting>();
let unanswered = trouble ? [...UNANSWERED] : [];

const say = (data: ScheduleEvent) => emit({ kind: "feature", name: "schedule", data });

function draftOf(id: number): Draft {
  const draft = getStored(id);
  if (!draft) throw new CallError({ code: "not_found" });
  return draft;
}

function waiting(id: number): Waiting {
  const mail = planned.get(id);
  if (!mail || mail.state.kind === "sending") throw new CallError({ code: "already_sent" });
  return mail;
}

function plan(id: number, at: number, hidden: boolean): Waiting {
  const { account, to, subject, text, files } = draftOf(id);
  const lines = text.split("\n\n");
  const mail: Waiting = {
    id,
    account,
    to,
    subject,
    snippet: lines[1] ?? lines[0]!,
    has_files: files.length > 0,
    send_at: at,
    state: { kind: "waiting" },
    hidden,
  };
  planned.set(id, mail);
  takeOut(id);
  return mail;
}

function leave({ id, account }: Waiting): void {
  addSent(draftOf(id));
  planned.delete(id);
  removeStored(id);
  say({ kind: "sent", id, account, unconfirmed: false });
}

for (const [id, at] of TIMES) plan(id, at, false).state = (trouble && TROUBLE[id]) || { kind: "waiting" };

setInterval(() => {
  for (const mail of planned.values()) {
    if (mail.state.kind === "sending") leave(mail);
    else if (mail.state.kind === "waiting" && mail.send_at <= Date.now()) {
      mail.state = { kind: "sending" };
      say({ kind: "changed" });
    }
  }
}, TICK);

export const demo: Demo = {
  calls: {
    "schedule.list": ({ account }: ListOutbox): Outbox => {
      const mine = <T extends { account: string }>(mails: T[]) => mails.filter((mail) => !account || mail.account === account);
      const visible = [...planned.values()].filter((mail) => !mail.hidden).sort((a, b) => a.send_at - b.send_at);
      return { planned: mine(visible).map(({ hidden: _hidden, ...mail }) => mail), unanswered: mine(unanswered) };
    },
    "schedule.add": ({ id, at }: PlanMail): Planned => {
      const { hidden: _hidden, ...mail } = plan(id, at ?? Date.now() + UNDO_TIME, at === undefined);
      say({ kind: "changed" });
      return mail;
    },
    "schedule.pause": ({ id }: { id: number }) => {
      Object.assign(waiting(id), { state: { kind: "paused" }, hidden: false });
      say({ kind: "changed" });
    },
    "schedule.take_back": ({ id }: { id: number }) => {
      planned.delete(waiting(id).id);
      say({ kind: "changed" });
    },
    "schedule.remove": ({ id }: { id: number }) => {
      planned.delete(waiting(id).id);
      say({ kind: "changed" });
    },
    "schedule.dismiss": ({ id }: { id: number }) => {
      unanswered = unanswered.filter((mail) => mail.id !== id);
      say({ kind: "changed" });
    },
    "schedule.remind": ({ id, at }: RemindAt) => {
      const mail = UNANSWERED.find((entry) => entry.id === id);
      if (!mail) throw new CallError({ code: "not_found" });
      unanswered = [...unanswered.filter((entry) => entry.id !== id), ...(at <= Date.now() ? [mail] : [])];
      say({ kind: "changed" });
    },
  },
};
