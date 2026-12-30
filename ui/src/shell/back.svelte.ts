import { layers } from "$lib/state/layers.svelte";
import { place } from "$lib/state/place.svelte";
import { screen } from "$lib/state/screen.svelte";

const away = () => (screen.phone && place.page !== "mail") || place.folder !== "inbox";

/** What the back button does right now: close what lies on top, then go home, then nothing. */
export function back(): (() => void) | null {
  if (layers.count > 0) return () => layers.closeTop();
  if (away()) return () => place.go("inbox");
  return null;
}

/** So many steps back lead to something in Parcel. */
const steps = () => (screen.phone ? layers.count + (away() ? 1 : 0) : 0);
const entry = (): number => (history.state as { parcel?: number } | null)?.parcel ?? 0;

/**
 * On the website, the back button of a phone means the same as in an app. For that, the history of the browser gets one
 * entry for every step. They are made when a person opens something, because browsers skip entries that nobody asked for.
 * Has to run while a component is created.
 */
export function followHistory(): void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let own = false;

  const settle = () => {
    clearTimeout(timer);
    for (let at = entry() + 1; at <= steps(); at += 1) history.pushState({ parcel: at }, "");
    // A menu closes at the moment its sheet opens. After a short while it is clear what stays.
    if (entry() > steps()) {
      timer = setTimeout(() => {
        if (entry() <= steps()) return;
        own = true;
        history.go(steps() - entry());
      }, 300);
    }
  };

  $effect(() => {
    settle();
  });
  $effect(() => {
    const pop = () => {
      if (!own && entry() < steps()) back()?.();
      own = false;
      clearTimeout(timer);
      // What refuses to close, for example with a question, still counts.
      timer = setTimeout(settle, 0);
    };
    addEventListener("popstate", pop);
    return () => {
      removeEventListener("popstate", pop);
      clearTimeout(timer);
    };
  });
}
