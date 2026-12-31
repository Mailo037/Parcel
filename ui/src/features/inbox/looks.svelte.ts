import { SvelteSet } from "svelte/reactivity";
import type { Mail } from "$lib/api";
import { prefs } from "$lib/state/prefs.svelte";

/** What the person changed about single mails. It counts until Parcel closes. */
export const looks = {
  /** The pictures from the web were asked for. */
  pictures: new SvelteSet<number>(),
  /** In the dark theme: light mail shown dark, or dark mail shown on light paper. */
  turned: new SvelteSet<number>(),
};

/**
 * Whether the pictures from the web of a mail load. A loaded picture tells the sender that the mail was opened,
 * so in spam they wait for a click even when they load by themselves elsewhere.
 */
export const picturesOn = (mail: Mail): boolean => looks.pictures.has(mail.id) || (prefs.pictures && mail.folder !== "spam");
