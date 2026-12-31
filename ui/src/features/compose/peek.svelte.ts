import type { Upload, Uploads } from "./uploads.svelte";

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

export const namer = new Namer();
