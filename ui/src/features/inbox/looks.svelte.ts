import { SvelteSet } from "svelte/reactivity";

/** What the person changed about single mails. It counts until Parcel closes. */
export const looks = {
  /** The pictures from the web were asked for. */
  pictures: new SvelteSet<number>(),
  /** In the dark theme: light mail shown dark, or dark mail shown on light paper. */
  turned: new SvelteSet<number>(),
};
