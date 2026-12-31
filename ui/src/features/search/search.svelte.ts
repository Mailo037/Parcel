import type { FolderRole, MailRow } from "$lib/api";
import { t } from "$lib/i18n";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";
import { untrack } from "svelte";
import { box, type Lens } from "$features/inbox/box.svelte";
import { waits, type Group } from "$features/inbox/rows";
import { searchMail } from "./api";
import SearchHead from "./SearchHead.svelte";

const STORE = "parcel.searches";
/** So many searches are remembered on this device. */
const KEEP = 8;
/** Typing goes on for a moment before the list follows, so that it does not change with every letter. */
const WAIT = 250;
/** The order of the groups. The bin is never searched. */
export const FOLDERS: FolderRole[] = ["inbox", "drafts", "sent", "archive", "spam"];
export type Filter = "unread" | "starred" | "files";

/** What narrows the results down, in the order in which they are offered. */
export const FILTERS: { id: Filter; name: "search.unread" | "search.starred" | "search.files"; icon: "mailopen" | "star" | "clip" }[] = [
  { id: "unread", name: "search.unread", icon: "mailopen" },
  { id: "starred", name: "search.starred", icon: "star" },
  { id: "files", name: "search.files", icon: "clip" },
];

/** The words as the engine takes them: split at spaces, each one once. */
export function terms(words: string): string[] {
  const all: string[] = [];
  for (const word of words.split(/\s+/u)) {
    const clean = word.replaceAll('"', "");
    if (clean && !all.some((other) => other.toLowerCase() === clean.toLowerCase())) all.push(clean);
  }
  return all;
}

/** Results by folder, in the order of the folders, newest first in each. Snoozed mail is missing in its own, so it has a group. */
export function byFolder(rows: readonly MailRow[]): Group[] {
  const [inbox, ...others] = FOLDERS.map((folder) => ({
    label: t(`folder.${folder}`),
    rows: rows.filter((row) => row.folder === folder && !waits(row)),
  }));
  return [inbox!, { label: t("folder.snoozed"), rows: rows.filter(waits) }, ...others].filter((group) => group.rows.length > 0);
}

/** The newest search first, each one once, at most `KEEP`. */
export function remembered(list: readonly string[], words: string): string[] {
  const same = (other: string) => other.toLowerCase() === words.toLowerCase();
  return words ? [words, ...list.filter((other) => !same(other))].slice(0, KEEP) : [...list];
}

function load(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORE) ?? "[]");
    return Array.isArray(saved) ? saved.filter((entry): entry is string => typeof entry === "string").slice(0, KEEP) : [];
  } catch {
    return [];
  }
}

/** What is searched, how it is narrowed down, and what was searched before on this device. */
class Search {
  /** The search has the list. On the phone that begins with the field, on the desktop with the first word. */
  open = $state(false);
  /** What is in the field. */
  text = $state("");
  /** What the list shows. It follows `text` after a moment. */
  words = $state("");
  unread = $state(false);
  starred = $state(false);
  files = $state(false);
  recent = $state<string[]>(load());
  /** Set by the field on the desktop, so that `/` can reach it. */
  focus: () => void = () => {};
  #timer: ReturnType<typeof setTimeout> | undefined;

  get filtered(): boolean {
    return this.unread || this.starred || this.files;
  }

  /** On the phone: the field opens and the list is free for what is found. */
  start(): void {
    this.open = true;
    this.#show();
  }

  /** Somebody types. */
  type(text: string): void {
    this.text = text;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => this.run(), WAIT);
  }

  /** Searches for these words now. */
  run(text = this.text): void {
    clearTimeout(this.#timer);
    this.text = text;
    this.words = text.trim();
    if (this.words) this.open = true;
    this.#show();
  }

  /** The search was meant: it is kept for next time. */
  keep(): void {
    this.run();
    if (!this.words) return;
    this.recent = remembered(this.recent, this.words);
    this.#save();
  }

  forget(words: string): void {
    this.recent = this.recent.filter((other) => other !== words);
    this.#save();
  }

  toggle(filter: Filter): void {
    this[filter] = !this[filter];
    this.#show();
  }

  /** Without filters and in all mailboxes. */
  everywhere(): void {
    this.unread = this.starred = this.files = false;
    place.only(null);
    this.#show();
  }

  /** Back to the folder. */
  end(): void {
    clearTimeout(this.#timer);
    this.open = false;
    this.text = this.words = "";
    this.unread = this.starred = this.files = false;
    if (box.lens) box.lens = null;
  }

  #show(): void {
    if (!this.open || (!this.words && !screen.phone)) {
      if (box.lens) box.lens = null;
      return;
    }
    const words = this.words;
    const { unread, starred, files } = this;
    const lens: Lens = {
      title: words ? t("search.results", { words }) : t("search.title"),
      // Narrowed down, the head says it, with a way out.
      get empty() {
        return words && !(unread || starred || files || place.account) ? t("search.none") : "";
      },
      marks: terms(words),
      fetch: (cursor, limit) =>
        words
          ? searchMail({
              words,
              account: place.account ?? undefined,
              unread_only: unread,
              starred_only: starred,
              with_files: files,
              cursor,
              limit,
            })
          : Promise.resolve({ mails: [] }),
      groups: byFolder,
      Head: SearchHead,
      leaves: ({ folder }) => folder === "bin",
    };
    box.lens = lens;
  }

  #save(): void {
    try {
      localStorage.setItem(STORE, JSON.stringify(this.recent));
    } catch {
      // Private windows may refuse to store anything.
    }
  }
}

export const search = new Search();

/** Another folder ends the search. Its list is what the person wants to see now. */
export function followPlace(): void {
  $effect.root(() => {
    let last = place.folder;
    $effect(() => {
      const now = place.folder;
      if (now === last) return;
      last = now;
      untrack(() => search.end());
    });
  });
}
