import "./codes.css";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import CodeBlock from "./CodeBlock.svelte";
import CodeCard from "./CodeCard.svelte";
import CodeChip from "./CodeChip.svelte";
import { codes } from "./codes.svelte";

/** Codes that a mail brings, for example to sign in somewhere. The engine finds them, this shows them ready to be copied. */
export const code: Feature = {
  id: "codes",
  start: () => codes.start(),
  RowExtra: CodeChip,
  MailTop: CodeBlock,
  Layers: CodeCard,
  mailMenu: (mail) => (mail.code ? [{ text: t("code.copy"), icon: "copy", act: () => void codes.copy(mail, true) }] : []),
};
