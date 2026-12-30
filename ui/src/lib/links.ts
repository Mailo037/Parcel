import { host } from "$lib/api";
import { copy } from "$lib/copy";
import { t } from "$lib/i18n";
import type { MenuGroups } from "$lib/state/menu.svelte";
import { notices } from "$lib/state/notices.svelte";

export const openLink = (href: string): void =>
  void host()
    .openLink(href)
    .catch((error: unknown) => notices.fail(error));

/** What people see of a link: an address without the technical word before it. */
export const plainLink = (href: string): string => {
  const [, address] = /^(?:mailto|tel):([^?]*)/i.exec(href) ?? [];
  if (address === undefined) return href;
  try {
    return decodeURIComponent(address);
  } catch {
    return address;
  }
};

/** Long press on a link. The text of a link can lie about where it goes, so the menu gets `plainLink` as its head. */
export const linkMenu = (href: string): MenuGroups => [
  [
    { text: t("mail.open_link"), icon: "open", act: () => openLink(href) },
    { text: /^mailto:/i.test(href) ? t("mail.copy_address") : t("mail.copy_link"), icon: "copy", act: () => copy(plainLink(href)) },
  ],
];
