import type { Phone } from "$lib/api";
import { prefs } from "$lib/state/prefs.svelte";
import { screen } from "$lib/state/screen.svelte";
import { back } from "./back.svelte";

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
