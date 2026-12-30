import type { Draft, Planned, Unanswered } from "$lib/api";
import { SAMPLES } from "$features/inbox/samples";
import { quickChoices } from "./times";

const HOUR = 3_600_000;
const now = new Date();
const at = (days: number, hour: number, minute = 0) =>
  new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour, minute).getTime();
const monday = () => {
  const choices = quickChoices();
  return (choices.find((choice) => choice.id === "monday") ?? choices.find((choice) => choice.id === "tomorrow"))!.at;
};

/**
 * Finished mail for the demo, by its number. Everything in here is invented.
 * The demo of the window where mail is written can keep its own drafts in here too: both demos then know the same mail.
 */
export const drafts = new Map<number, Draft>(
  (
    [
      {
        id: 9001,
        account: "studio",
        to: [{ name: "Helena Brandt", address: "helena@brandt-books.example" }],
        cc: [],
        bcc: [{ name: "", address: "archive@lindholm.example" }],
        subject: "Quote for the reading nook",
        text: "Dear Helena,\n\nhere is the quote for the reading nook, with oak and with ash. The oak version takes one week longer.\n\nMara",
        remind_days: 3,
        files: [{ id: 1, name: "quote-reading-nook.pdf", mime: "application/pdf", size: 310_000, kind: "document" }],
        original_intro: "Yesterday, Helena Brandt wrote:",
        original: {
          how: "reply",
          from: { name: "Helena Brandt", address: "helena@brandt-books.example" },
          to: [{ name: "Mara Lindholm", address: "hello@lindholm.example" }],
          subject: "A reading nook for the shop",
          date: at(-1, 16, 20),
          text: "Hello Mara,\n\nwe would like a place to read by the window, for two people. Could you tell us what it costs in oak and in ash?\n\nHelena",
        },
      },
      {
        id: 9002,
        account: "club",
        to: [{ name: "Rowing crew", address: "crew@northquay-rowing.example" }],
        cc: [
          { name: "Priya Raman", address: "priya@northquay-rowing.example" },
          { name: "", address: "boathouse@northquay-rowing.example" },
        ],
        bcc: [],
        subject: "Training plan for February",
        text: "Hi all,\n\nthe plan for February is ready. New: we row on Thursdays as soon as the ice is gone.\n\nMara",
        files: [],
      },
      {
        id: 9003,
        account: "home",
        to: [{ name: "Ana Kovač", address: "ana@kovac.example" }],
        cc: [],
        bcc: [],
        subject: "Happy birthday, Ana",
        text: "Ana!\n\nHappy birthday. The present is too big for the post, so you have to come and get it.\n\nMara",
        files: [],
      },
      {
        id: 9004,
        account: "studio",
        to: [{ name: "Kiln & Co.", address: "office@kilnandco.example" }],
        cc: [],
        bcc: [],
        subject: "Order for March",
        text: "Hello,\n\nplease reserve 40 of the matt tiles for March.\n\nMara",
        files: [],
      },
    ] satisfies Draft[]
  ).map((draft) => [draft.id, draft]),
);

/** When the samples leave. Always ahead, however late the demo is opened. */
export const TIMES: [id: number, at: number][] = [
  [9001, Math.ceil((now.getTime() + 3 * HOUR) / HOUR) * HOUR],
  [9002, at(1, 8)],
  [9003, at(1, 18, 30)],
  [9004, monday()],
];

/** What can go wrong, for the demo with `?trouble` in the address. */
export const TROUBLE: Record<number, Planned["state"]> = {
  9003: { kind: "failed", code: "recipient_refused", refused: ["ana@kovac.example"] },
  9001: { kind: "retrying", code: "provider_busy", next: now.getTime() + 12 * 60_000 },
};
const asked = SAMPLES.findIndex((sample) => sample.folder === "sent");
export const UNANSWERED: Unanswered[] = [
  {
    id: 1,
    account: "studio",
    to: [{ name: "Jonas Weber", address: "jonas@weber-joinery.example" }],
    subject: SAMPLES[asked]!.subject,
    message_id: "<first-round@lindholm.example>",
    // The demo of the inbox numbers its samples from 1.
    mail: asked + 1,
    sent_at: at(-4, 16, 20),
    due_at: at(-1, 16, 20),
  },
];
