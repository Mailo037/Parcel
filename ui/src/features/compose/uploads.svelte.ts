import { CallError, host, type DraftFile, type FileKind } from "$lib/api";
import { fileSize, t } from "$lib/i18n";
import { notices } from "$lib/state/notices.svelte";
import { attachFile, detachFile, readFile, renameFile, uploadPiece } from "./api";

const PIECE = 750_000;
/** For all files of a mail together. The engine takes a little more, but this is the number people read. */
export const FILES_LIMIT = 25_000_000;

/** What Parcel can show of a file itself. Everything else only the person who gets it opens. */
export type Sight = "image" | "text";

const TEXT = /\.(txt|md|csv|tsv|json|log|xml|ya?ml|ini|ics|vcf)$/i;
/** More text than anybody reads to check a file. */
const TEXT_LIMIT = 1_000_000;

/** Without folders, as the engine keeps it. */
export const cleanName = (name: string): string => (name.split(/[/\\]/).pop() ?? "").trim();

export class Upload {
  /** Its number in the engine, once it was announced there. */
  id: number | null = null;
  name = $state("");
  state = $state<"loading" | "done" | "failed">("loading");
  /** Bytes that have arrived. */
  sent = $state(0);
  /** Why it failed. */
  error: unknown;

  constructor(
    name: string,
    readonly size: number,
    readonly kind: FileKind,
    readonly mime: string,
    readonly source: File | null = null,
  ) {
    this.name = name;
  }

  get sight(): Sight | null {
    if (this.mime.startsWith("image/")) return "image";
    if (this.mime.startsWith("text/") || this.mime === "application/json" || (!this.mime && TEXT.test(this.name))) return "text";
    return null;
  }

  /** What it holds: from this device while it is here, from the engine after that. */
  async content(): Promise<Blob> {
    if (this.source) return this.source;
    if (this.id === null || this.state !== "done") throw new CallError({ code: "not_found" });
    const { mime, data } = await readFile(this.id);
    return new Blob([Uint8Array.from(atob(data), (char) => char.charCodeAt(0))], { type: mime });
  }

  /** The beginning of a text file, as text. */
  async text(): Promise<string> {
    return (await this.content()).slice(0, TEXT_LIMIT).text();
  }
}

const known = (file: DraftFile): Upload =>
  Object.assign(new Upload(file.name, file.size, file.kind, file.mime), { id: file.id, state: "done" as const });
const fresh = (file: File): Upload =>
  new Upload(file.name, file.size, file.type.startsWith("image/") ? "image" : "document", file.type, file);

const base64 = (piece: Blob) =>
  new Promise<string>((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(String(reader.result).split(",")[1] ?? "");
    // Moved, deleted or changed since it was chosen.
    reader.onerror = () => fail(new CallError({ code: "not_found", detail: reader.error?.message }));
    reader.readAsDataURL(piece);
  });

/** A file that the engine does not know any more is gone as well. */
async function detach(id: number): Promise<void> {
  try {
    await detachFile(id);
  } catch (error) {
    if (CallError.from(error).code !== "not_found") throw error;
  }
}

/** Puts a copy where downloads go. */
export async function saveCopy(file: Upload): Promise<void> {
  try {
    await host().saveData(file.name, await file.content());
    notices.say(t("files.saved", { name: file.name }));
  } catch (error) {
    notices.fail(error);
  }
}

/** The files of one mail. New ones travel to the engine one after the other. */
export class Uploads {
  readonly #draft: number;
  #queue: Promise<void> = Promise.resolve();
  list = $state.raw<Upload[]>([]);
  readonly busy = $derived(this.list.some((file) => file.state === "loading"));
  readonly failed = $derived(this.list.filter((file) => file.state === "failed"));

  constructor(draft: number, files: DraftFile[]) {
    this.#draft = draft;
    this.list = files.map(known);
  }

  /** Takes the files that still fit and says how many do not. */
  add(files: readonly File[]): void {
    let room = FILES_LIMIT - this.list.reduce((sum, file) => sum + file.size, 0);
    let over = 0;
    for (const file of files) {
      if (file.size > room) {
        over += 1;
        continue;
      }
      room -= file.size;
      const upload = fresh(file);
      this.list = [...this.list, upload];
      this.#enqueue(upload);
    }
    if (over > 0) notices.say(t("compose.too_large", { n: over, size: fileSize(FILES_LIMIT) }));
  }

  retry(file: Upload): void {
    file.state = "loading";
    file.sent = 0;
    this.#enqueue(file);
  }

  async remove(file: Upload): Promise<void> {
    this.list = this.list.filter((other) => other !== file);
    try {
      if (file.id !== null) await detach(file.id);
    } catch (error) {
      if (file.state === "loading") file.state = "failed";
      file.error ??= error;
      this.list = [...this.list, file];
      notices.fail(error);
    }
  }

  /** Shows the new name at once. A file that the engine does not know yet takes it along when it is announced. */
  async rename(file: Upload, wanted: string): Promise<void> {
    const name = cleanName(wanted);
    const before = file.name;
    if (!name || name === before) return;
    file.name = name;
    if (file.id === null) return;
    try {
      await renameFile({ file: file.id, name });
    } catch (error) {
      if (file.name === name) file.name = before;
      notices.fail(error);
    }
  }

  async removeFailed(): Promise<void> {
    await Promise.all(this.failed.map((file) => this.remove(file)));
  }

  /** Waits until nothing is on its way any more, whatever became of it. */
  async settled(): Promise<void> {
    while (this.busy) await this.#queue;
  }

  #enqueue(file: Upload): void {
    this.#queue = this.#queue.then(() => this.#upload(file));
  }

  async #upload(file: Upload): Promise<void> {
    const { source } = file;
    const removed = () => !this.list.includes(file);
    if (!source || removed()) return;
    try {
      // What is left of a try that failed.
      if (file.id !== null) await detach(file.id);
      const name = file.name;
      file.id = (await attachFile({ id: this.#draft, name, mime: source.type, size: source.size })).id;
      if (removed()) return await detach(file.id);
      // Renamed while it was being announced.
      if (file.name !== name) await renameFile({ file: file.id, name: file.name });
      for (let offset = 0; offset < source.size && !removed(); offset += PIECE) {
        const piece = source.slice(offset, offset + PIECE);
        await uploadPiece({ file: file.id, offset, data: await base64(piece) });
        file.sent = offset + piece.size;
      }
      if (!removed()) file.state = "done";
    } catch (error) {
      if (removed()) return;
      file.state = "failed";
      file.error = error;
      notices.fail(error);
    }
  }
}
