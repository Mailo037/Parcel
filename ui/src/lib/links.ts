import { host } from "$lib/api";
import { copy } from "$lib/copy";
import { t } from "$lib/i18n";
import type { MenuGroups, MenuHead } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";

export const openLink = (href: string): void =>
  void host()
    .openLink(href)
    .catch((error: unknown) => notices.fail(error));

/** These turn the reading direction around, so that an address could look like another one. */
const TURNS = /[\u202a-\u202e\u2066-\u2069]/g;

/** What people copy of a link: an address without the technical word before it. */
export function plainLink(href: string): string {
  const [, address] = /^(?:mailto|tel):([^?]+)/i.exec(href) ?? [];
  if (address === undefined) return href;
  try {
    return decodeURIComponent(address).replace(TURNS, "");
  } catch {
    return address;
  }
}

/** Where a link really goes. Its text can lie about that, and so can a name before the server. */
export function linkHead(href: string): MenuHead {
  if (!/^https?:/i.test(href) || !URL.canParse(href)) return [plainLink(href).replace(TURNS, "")];
  const { host, pathname, search, hash } = new URL(href);
  const rest = pathname + search + hash;
  return rest === "/" ? [host] : [host, rest];
}

export const linkMenu = (href: string): MenuGroups => [
  [
    { text: t("mail.open_link"), icon: "open", act: () => openLink(href) },
    { text: /^mailto:[^?]/i.test(href) ? t("mail.copy_address") : t("mail.copy_link"), icon: "copy", act: () => copy(plainLink(href)) },
  ],
];
