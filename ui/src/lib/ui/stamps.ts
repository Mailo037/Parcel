import type { Color, Stamp } from "$lib/api/types.gen";
import { prefs } from "$lib/state/prefs.svelte";

/** The perforated paper, 40 x 48. */
export const PAPER =
  "M0 0H0.75a1.75 1.75 0 0 0 3.5 0H5.75a1.75 1.75 0 0 0 3.5 0H10.75a1.75 1.75 0 0 0 3.5 0H15.75a1.75 1.75 0 0 0 3.5 0H20.75a1.75 1.75 0 0 0 3.5 0H25.75a1.75 1.75 0 0 0 3.5 0H30.75a1.75 1.75 0 0 0 3.5 0H35.75a1.75 1.75 0 0 0 3.5 0H40V0.65a1.75 1.75 0 0 0 0 3.5V5.45a1.75 1.75 0 0 0 0 3.5V10.25a1.75 1.75 0 0 0 0 3.5V15.05a1.75 1.75 0 0 0 0 3.5V19.85a1.75 1.75 0 0 0 0 3.5V24.65a1.75 1.75 0 0 0 0 3.5V29.45a1.75 1.75 0 0 0 0 3.5V34.25a1.75 1.75 0 0 0 0 3.5V39.05a1.75 1.75 0 0 0 0 3.5V43.85a1.75 1.75 0 0 0 0 3.5V48H39.25a1.75 1.75 0 0 0 -3.5 0H34.25a1.75 1.75 0 0 0 -3.5 0H29.25a1.75 1.75 0 0 0 -3.5 0H24.25a1.75 1.75 0 0 0 -3.5 0H19.25a1.75 1.75 0 0 0 -3.5 0H14.25a1.75 1.75 0 0 0 -3.5 0H9.25a1.75 1.75 0 0 0 -3.5 0H4.25a1.75 1.75 0 0 0 -3.5 0H0V47.35a1.75 1.75 0 0 0 0 -3.5V42.55a1.75 1.75 0 0 0 0 -3.5V37.75a1.75 1.75 0 0 0 0 -3.5V32.95a1.75 1.75 0 0 0 0 -3.5V28.15a1.75 1.75 0 0 0 0 -3.5V23.35a1.75 1.75 0 0 0 0 -3.5V18.55a1.75 1.75 0 0 0 0 -3.5V13.75a1.75 1.75 0 0 0 0 -3.5V8.95a1.75 1.75 0 0 0 0 -3.5V4.15a1.75 1.75 0 0 0 0 -3.5z";

/** The stamps that draw from the mailbox instead of a picture. */
export type Drawn = Extract<Stamp, "logo" | "letter">;
export type Picture = Exclude<Stamp, Drawn>;

/** Stamp pictures: three flat layers each. Colours come from `data-tone` in tokens.css. */
export const STAMPS: Record<Picture, readonly [string, string, string]> = {
  home: [
    "M5 33c7-5 23-6 30-1v11H5z",
    "M11.5 24.5 20 17l8.5 7.5V38h-17z",
    "M20 12.5 32 23l-2.2 2.5L20 17l-9.8 8.5L8 23zM17.5 29.5h5V38h-5z",
  ],
  private: [
    "M20 10.5a13.5 13.5 0 1 1 0 27 13.5 13.5 0 0 1 0-27z",
    "M13.6 22v-2.6a6.4 6.4 0 0 1 12.8 0V22h.6a1.5 1.5 0 0 1 1.5 1.5V32a1.5 1.5 0 0 1-1.5 1.5H13a1.5 1.5 0 0 1-1.5-1.5v-8.5A1.5 1.5 0 0 1 13 22zm3 0h6.8v-2.6a3.4 3.4 0 0 0-6.8 0z",
    "M20 25a1.9 1.9 0 0 1 1 3.5V31h-2v-2.5a1.9 1.9 0 0 1 1-3.5z",
  ],
  studio: [
    "M8 38V15.5c0-.9 1-1.3 1.6-.7L32 37.3c.5.5.1 1.4-.6 1.4H8.7A.7.7 0 0 1 8 38zm5.5-4.5h8.3l-8.3-8.3z",
    "M27.5 9.5l4.8 4.8-14 14-4.8-4.8z",
    "M13.5 23.5l4.8 4.8-6.3 1.9a.4.4 0 0 1-.5-.5z",
  ],
  club: [
    "M27 9.5a5 5 0 1 1 0 10 5 5 0 0 1 0-10z",
    "M5 33.5c2.5 0 2.5-1.5 5-1.5s2.5 1.5 5 1.5 2.5-1.5 5-1.5 2.5 1.5 5 1.5 2.5-1.5 5-1.5 2.5 1.5 5 1.5V43H5z",
    "M7 27h26l-3.5 4.5h-19zM18.7 14h2.2v12h-2.2zM22 15.5l7 9.5h-7z",
  ],
  other: [
    "M5 34l9-12 7 8 5-6 9 10v9H5z",
    "M14 22l3.6 4.1-3 2-3-1.5zM26 24l3.2 3.5-2.6 1.5-2.3-2.5z",
    "M27 10.5a3.5 3.5 0 1 1 0 7 3.5 3.5 0 0 1 0-7z",
  ],
  work: [
    "M8 19h24a3 3 0 0 1 3 3v13a3 3 0 0 1-3 3H8a3 3 0 0 1-3-3V22a3 3 0 0 1 3-3z",
    "M15 19v-3a2.5 2.5 0 0 1 2.5-2.5h5A2.5 2.5 0 0 1 25 16v3h-2.6v-2.9h-4.8V19zM5 26.5h30V29H5z",
    "M17.5 24.5h5v6.5h-5z",
  ],
  family: [
    "M18.6 38.6 8.4 28.6a6.6 6.6 0 0 1 9.3-9.3l2.3 2.3 2.3-2.3a6.6 6.6 0 0 1 9.3 9.3L21.4 38.6a2 2 0 0 1-2.8 0z",
    "M29.4 16.4l-3.3-3.2a2 2 0 0 1 2.8-2.8l.5.5.5-.5a2 2 0 0 1 2.8 2.8z",
    "M13 22.6a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8z",
  ],
  travel: [
    "M6 24.8 33.6 12.2c.4-.2.8.2.7.6L27.2 36a.7.7 0 0 1-1.1.3l-6.6-5.6z",
    "M19.5 30.7 34.1 12.6 21.6 35.4a.6.6 0 0 1-1.1-.1z",
    "M6.5 37.5a3.2 3.2 0 0 1 6-1.6 2.6 2.6 0 0 1 3.7 2.3v.3H6.5z",
  ],
};

/** The pictures, in the order a new mailbox gets them. */
export const PICTURE_NAMES = Object.keys(STAMPS) as Picture[];

/** Every stamp a person can choose: the pictures, then the ones drawn from the mailbox. */
export const STAMP_NAMES: readonly Stamp[] = [...PICTURE_NAMES, "logo", "letter"];

/** The colours a mailbox can have, in the order new mailboxes get them. */
export const COLORS: readonly Color[] = [
  "blue",
  "teal",
  "violet",
  "green",
  "orange",
  "rose",
  "sky",
  "amber",
  "plum",
  "red",
  "lime",
  "slate",
];

/**
 * The `data-tone` of a mailbox's stamp and paper: its own colour, or the colour of its picture when the person turned
 * mailbox colours off. Without a mailbox it is the tone of "other".
 */
export function tone(mailbox: { stamp: Stamp; color?: Color } | undefined): Stamp | Color {
  if (!mailbox) return "other";
  return prefs.colors && mailbox.color ? mailbox.color : mailbox.stamp;
}
