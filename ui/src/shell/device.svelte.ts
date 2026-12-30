import type { Phone } from "$lib/api";
import { layers } from "$lib/state/layers.svelte";
import { place } from "$lib/state/place.svelte";
import { prefs } from "$lib/state/prefs.svelte";
import { screen } from "$lib/state/screen.svelte";

/** What the back button does right now: close what lies on top, then go home, then nothing. */
export function back(): (() => void) | null {
  if (layers.count > 0) return () => layers.closeTop();
  if ((screen.phone && place.page !== "mail") || place.folder !== "inbox") return () => place.go("inbox");
  return null;
}

/** Joins the interface with the phone around it. Has to run while a component is created. */
export function follow(phone: Phone): void {
  const edges = phone.onEdges((edges) => {
    for (const [side, size] of Object.entries(edges)) document.documentElement.style.setProperty(`--safe-${side}`, `${size}px`);
  });
  void edges.catch(() => {}).then(() => phone.ready());

  $effect(() => phone.onBack(back()));
  $effect(() => {
    const light = screen.theme === "light";
    phone.bars({ darkTop: light && (!screen.phone || screen.lightTop), darkBottom: light, theme: prefs.theme });
  });
}
