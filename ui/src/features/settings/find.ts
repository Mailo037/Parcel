import type { SettingsPage } from "$lib/feature";
import { still } from "$lib/ui/elastic";
import { plain } from "./languages";

/** A page, or one thing on it, that fits what somebody typed into the search of the settings. */
export interface Hit {
  page: SettingsPage;
  /** What fits on the page. Without it the name of the page itself fits. */
  text?: string;
}

/** Every word has to be in the name of the page or in one thing on it. The pages keep their order. */
export function findSettings(pages: readonly SettingsPage[], words: string, name: (page: SettingsPage) => string): Hit[] {
  const wanted = plain(words).split(/\s+/).filter(Boolean);
  if (wanted.length === 0) return [];
  const fits = (text: string) => wanted.every((word) => plain(text).includes(word));
  return pages.flatMap((page) => {
    const title = name(page);
    const own = fits(title) ? [{ page }] : [];
    const seen = new Set([plain(title)]);
    const things = (page.finds?.() ?? []).filter((text) => {
      const key = plain(text);
      if (seen.has(key) || !fits(text)) return false;
      seen.add(key);
      return true;
    });
    return [...own, ...things.map((text) => ({ page, text }))];
  });
}

/** How long a found thing stays lit before it fades. */
const LIT = 1600;

/** Brings the thing with this text on an open page into view and lights it up for a moment. */
export function shine(body: Element, text: string): void {
  const wanted = plain(text).trim();
  const all = [...body.querySelectorAll<HTMLElement>("h3, b, span, label, p, button")];
  const own = (element: HTMLElement) => plain(element.textContent ?? "").trim();
  const hit = all.find((element) => own(element) === wanted) ?? all.find((element) => own(element).includes(wanted));
  if (!hit) return;
  const place = hit.closest<HTMLElement>(".setrow, .boxrow, .tog, button") ?? hit;
  place.scrollIntoView({ block: "nearest", behavior: still() ? "auto" : "smooth" });
  place.dataset.found = "true";
  setTimeout(() => delete place.dataset.found, LIT);
}
