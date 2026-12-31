import type { Draft, DraftContent, OriginalMail, Person } from "$lib/api";
import { addPeople, isAddress, parsePeople } from "./people";
import { Saver } from "./saver";
import { Uploads } from "./uploads.svelte";

export const REMIND_DAYS = 3;
export const FIELDS = ["to", "cc", "bcc"] as const;
export type Field = (typeof FIELDS)[number];

/** One mail while somebody writes it. */
export class Letter {
  readonly id: number;
  readonly original: OriginalMail | undefined;
  readonly files: Uploads;
  readonly saver: Saver;

  account = $state("");
  people = $state.raw<Record<Field, Person[]>>({ to: [], cc: [], bcc: [] });
  /** Text in a field of people that is not a person yet. */
  typed = $state<Record<Field, string>>({ to: "", cc: "", bcc: "" });
  subject = $state("");
  text = $state("");
  /** The lines above the original mail. Undefined leaves the original out. */
  intro = $state<string | undefined>();
  remind = $state(false);
  /** The time the person chose. Null means right away. */
  at = $state<number | null>(null);
  /** Cc and Bcc are open. */
  more = $state(false);
  /** Send was pressed. It goes out as soon as its files have arrived. */
  sending = $state(false);
  /** It waits in `schedule` and only pauses there while the window is open. */
  planned: boolean;
  /** Closing has failed before. */
  stuck = false;
  /** Counts how often the window opened and closed. Work from an earlier time has nothing to say any more. */
  turn = 0;
  /** The engine is getting the last word on it, and it cannot come back before that. */
  final = false;
  /** Where the cursor was in the text, so that it stays there when the window changes between desktop and phone. */
  caret: [number, number] | null = null;

  readonly content = $derived<DraftContent>({
    account: this.account,
    to: this.all("to"),
    cc: this.all("cc"),
    bcc: this.all("bcc"),
    subject: this.subject,
    text: this.text,
    original_intro: this.intro,
    remind_days: this.remind ? REMIND_DAYS : undefined,
  });

  /** `intro` stands above the original in a new answer. The engine hears of it with the first save. */
  constructor(draft: Draft, at: number | null = null, planned = false, intro?: string) {
    this.id = draft.id;
    this.original = draft.original;
    this.account = draft.account;
    this.people = { to: draft.to, cc: draft.cc, bcc: draft.bcc };
    this.more = draft.cc.length + draft.bcc.length > 0;
    this.subject = draft.subject;
    this.text = draft.text;
    this.intro = draft.original_intro;
    this.remind = draft.remind_days !== undefined;
    this.at = at !== null && at > Date.now() ? at : null;
    this.planned = planned;
    this.files = new Uploads(draft.id, draft.files);
    this.saver = new Saver(() => ({ id: this.id, ...this.content }));
    this.intro ??= intro;
  }

  /** Forgets a time that has passed, also when the mail only waits for its files. True when it was one. */
  forgetTime(): boolean {
    const over = this.at !== null && this.leavesAt === null;
    if (over) {
      this.at = null;
      this.sending = false;
    }
    return over;
  }

  /** When it goes out. A time that has passed meanwhile means right away. */
  get leavesAt(): number | null {
    return this.at !== null && this.at > Date.now() ? this.at : null;
  }

  /** The people of a field, with the text that somebody is still typing. */
  all(field: Field): Person[] {
    return addPeople(this.people[field], parsePeople(this.typed[field]));
  }

  add(field: Field, people: readonly Person[]): void {
    this.people = { ...this.people, [field]: addPeople(this.people[field], people) };
  }

  remove(field: Field, person: Person): void {
    this.people = { ...this.people, [field]: this.people[field].filter((other) => other !== person) };
  }

  /** Turns typed text into people. */
  settle(fields: readonly Field[] = FIELDS): void {
    for (const field of fields) {
      this.add(field, parsePeople(this.typed[field]));
      this.typed[field] = "";
    }
  }

  /** The first thing that keeps it from going out, and the field where it is. */
  get problem(): { field: Field; wrong?: Person } | null {
    if (FIELDS.every((field) => this.all(field).length === 0)) return { field: "to" };
    for (const field of FIELDS) {
      const wrong = this.all(field).find((person) => !isAddress(person.address));
      if (wrong) return { field, wrong };
    }
    return null;
  }
}
