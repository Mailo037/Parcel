import { host } from "$lib/api";
import { t } from "$lib/i18n";
import { notices } from "$lib/state/notices.svelte";

/**
 * Puts a text where it can be pasted from. Answers whether the device itself tells the person about it.
 * `secret` is for what nobody should read over the shoulder, such as a code.
 */
export async function toClipboard(text: string, secret = false): Promise<boolean> {
  const phone = host().phone;
  if (phone) return phone.copy(text, secret);
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    // Browsers know the clipboard only on pages with a certificate, and your own server at home may have none.
    // Some also refuse it and still allow the old way.
    byHand(text);
  }
  return false;
}

function byHand(text: string): void {
  const before = document.activeElement;
  const field = document.createElement("textarea");
  field.value = text;
  field.readOnly = true;
  field.style.cssText = "position: fixed; opacity: 0";
  document.body.append(field);
  field.select();
  const done = document.execCommand("copy");
  field.remove();
  if (before instanceof HTMLElement) before.focus({ preventScroll: true });
  if (!done) throw new Error("the browser refused to copy");
}

/** Copies something from a menu and says so. */
export const copy = (text: string): void =>
  void toClipboard(text)
    .then((told) => told || notices.say(t("common.copied")))
    .catch((error: unknown) => notices.fail(error));
