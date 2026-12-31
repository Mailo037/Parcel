import { notices } from "$lib/state/notices.svelte";
import type { Upload, Uploads } from "./uploads.svelte";
import { Zoom } from "./zoom.svelte";

/** Long enough for the sheet to fade out with the picture still in it. */
const FADE = 600;

/** Looking at a file before it leaves. */
class Viewer {
  open = $state(false);
  file = $state.raw<Upload | null>(null);
  /** The picture, as an address inside of this window. */
  url = $state<string | null>(null);
  text = $state<string | null>(null);
  /** It could not be read or drawn. */
  broken = $state(false);
  readonly zoom = new Zoom();
  #asked = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  async show(file: Upload): Promise<void> {
    const asked = ++this.#asked;
    clearTimeout(this.#timer);
    this.#clear();
    this.file = file;
    this.broken = false;
    this.zoom.reset();
    this.zoom.moves = file.sight === "image";
    this.open = true;
    try {
      if (file.sight === "image") {
        const blob = await file.content();
        if (asked === this.#asked) this.url = URL.createObjectURL(blob);
      } else {
        const text = await file.text();
        if (asked === this.#asked) this.text = text;
      }
    } catch (error) {
      if (asked !== this.#asked) return;
      this.close();
      notices.fail(error);
    }
  }

  close(): void {
    this.#asked++;
    this.open = false;
    this.#timer = setTimeout(() => this.#clear(), FADE);
  }

  #clear(): void {
    if (this.url) URL.revokeObjectURL(this.url);
    this.url = null;
    this.text = null;
  }
}

/** Giving a file another name. */
class Namer {
  open = $state(false);
  file = $state.raw<Upload | null>(null);
  files = $state.raw<Uploads | null>(null);
  name = $state("");
  /** Opened, and the name was not marked yet. */
  fresh = false;

  show(files: Uploads, file: Upload): void {
    this.files = files;
    this.file = file;
    this.name = file.name;
    this.fresh = true;
    this.open = true;
  }

  save(): void {
    if (this.files && this.file) void this.files.rename(this.file, this.name);
    this.close();
  }

  close(): void {
    this.open = false;
  }
}

export const viewer = new Viewer();
export const namer = new Namer();
