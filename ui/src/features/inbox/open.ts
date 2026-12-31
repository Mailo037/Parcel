import { tick } from "svelte";
import { layers } from "$lib/state/layers.svelte";
import { place } from "$lib/state/place.svelte";
import { getMail } from "./api";
import { box } from "./box.svelte";

/** The button of a row on screen. The list of another folder can still be on its way out. */
export const rowOf = (id: number): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>(`[data-mail="${id}"] .hit`)].find((hit) => !hit.closest("[inert]")) ?? null;

/** Goes to a mail from anywhere, for example from its notification. Everything that lies on top closes. */
export async function openMail(id: number): Promise<void> {
  const mail = await getMail(id);
  for (let open = layers.count; open > 0; open -= 1) {
    layers.closeTop();
    await tick();
  }
  place.only(null);
  place.go("inbox");
  // The list loads at the same time and must not choose another one.
  box.mail = mail;
  await box.show(mail);
}
