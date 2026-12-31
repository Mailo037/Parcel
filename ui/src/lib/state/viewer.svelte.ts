import { notices } from "$lib/state/notices.svelte";
import { Zoom } from "$lib/ui/zoom.svelte";

/** What Parcel can show of a file itself. Everything else opens elsewhere. */
export type Sight = "image" | "text";

const TEXT = /\.(txt|md|csv|tsv|json|log|xml|ya?ml|ini|ics|vcf)$/i;
/** More text than anybody reads to look at a file. */
const TEXT_LIMIT = 1_000_000;
/** Long enough for the sheet to fade out with the picture still in it. */
const FADE = 600;

export function sightOf(mime: string, name: string): Sight | null {
  if (mime.startsWith("image/")) return "image";
  if (mime.startsWith("text/") || mime === "application/json") return "text";
  // Mail programs often send text files as plain bytes.
  if ((!mime || mime === "application/octet-stream") && TEXT.test(name)) return "text";
  return null;
}

/** A file to look at, from wherever it lies. `name` may change while it is shown. */
export interface Viewable {
  readonly name: string;
  readonly size: number;
  readonly sight: Sight;
  load(): Promise<Blob>;
  save(): Promise<void>;
}

/** Looking at a file inside Parcel: an attached picture or text, of a mail that came or one being written. */
class Viewer {
  open = $state(false);
  item = $state.raw<Viewable | null>(null);
  /** The picture, as an address inside of this window. */
  url = $state<string | null>(null);
  text = $state<string | null>(null);
  /** It could not be read or drawn. */
  broken = $state(false);
  readonly zoom = new Zoom();
  #asked = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;

  async show(item: Viewable): Promise<void> {
    const asked = ++this.#asked;
    clearTimeout(this.#timer);
    this.#clear();
    this.item = item;
    this.broken = false;
    this.zoom.reset();
    this.zoom.moves = item.sight === "image";
    this.open = true;
    try {
      const blob = await item.load();
      if (asked !== this.#asked) return;
      if (item.sight === "image") this.url = URL.createObjectURL(blob);
      else this.text = await blob.slice(0, TEXT_LIMIT).text();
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

export const viewer = new Viewer();
