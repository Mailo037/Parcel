import { CallError, type DraftFile, type FileKind } from "$lib/api";
import { fileSize, t } from "$lib/i18n";
import { notices } from "$lib/state/notices.svelte";
import { attachFile, detachFile, uploadPiece } from "./api";

const PIECE = 750_000;
/** For all files of a mail together. The engine takes a little more, but this is the number people read. */
export const FILES_LIMIT = 25_000_000;

export class Upload {
  /** Its number in the engine, once it was announced there. */
  id: number | null = null;
  state = $state<"loading" | "done" | "failed">("loading");
  /** Bytes that have arrived. */
  sent = $state(0);
  /** Why it failed. */
  error: unknown;

  constructor(
    readonly name: string,
    readonly size: number,
    readonly kind: FileKind,
    readonly source: File | null = null,
  ) {}
}

const known = (file: DraftFile): Upload => Object.assign(new Upload(file.name, file.size, file.kind), { id: file.id, state: "done" });
const fresh = (file: File): Upload => new Upload(file.name, file.size, file.type.startsWith("image/") ? "image" : "document", file);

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
      file.id = (await attachFile({ id: this.#draft, name: source.name, mime: source.type, size: source.size })).id;
      if (removed()) return await detach(file.id);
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
