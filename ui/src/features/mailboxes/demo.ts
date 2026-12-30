import type { Account, AddAccount, Discovery, Provider, Stamp, UpdateAccount } from "$lib/api";
import { CallError } from "$lib/api";
import { emit, type Demo } from "$lib/api/demo";

const mailbox = (id: Stamp, name: string, address: string, provider: string): Account => ({
  id,
  name,
  address,
  sender_name: "Mara Lindholm",
  provider,
  stamp: id,
  state: { kind: "ready" },
  unread: 0,
});

export const accounts: Account[] = [
  mailbox("home", "Personal", "mara.l@gmail.example", "gmail"),
  mailbox("private", "Private", "mara.lindholm@proton.example", "proton"),
  mailbox("studio", "Studio", "hello@lindholm.example", "other"),
  mailbox("club", "Rowing club", "mara.rowing@outlook.example", "outlook"),
];

const providers: Provider[] = [
  { id: "gmail", name: "Gmail", featured: true, sign_in: ["app_password"], domains: ["gmail.com"], imap_off_by_default: false },
  { id: "proton", name: "Proton Mail", featured: true, sign_in: ["bridge"], domains: ["proton.me"], imap_off_by_default: false },
  { id: "outlook", name: "Outlook", featured: true, sign_in: ["oauth"], domains: ["outlook.com"], imap_off_by_default: false },
  { id: "icloud", name: "iCloud Mail", featured: true, sign_in: ["app_password"], domains: ["icloud.com"], imap_off_by_default: false },
  { id: "gmx", name: "GMX", featured: true, sign_in: ["password"], domains: ["gmx.net"], imap_off_by_default: true },
];

const find = (id: string): Account => {
  const account = accounts.find((entry) => entry.id === id);
  if (!account) throw new CallError({ code: "not_found" });
  return account;
};

export const demo: Demo = {
  calls: {
    "accounts.list": () => accounts,
    "accounts.providers": () => providers,
    "accounts.discover": ({ address }: { address: string }): Discovery => {
      const domain = address.split("@")[1] ?? "";
      const known = providers.find((provider) => provider.domains.includes(domain));
      return { provider: known?.id ?? "other", sign_in: known?.sign_in ?? ["password"] };
    },
    "accounts.add": ({ provider, address }: AddAccount): Account => {
      if (accounts.some((entry) => entry.address === address)) throw new CallError({ code: "already_connected" });
      const known = providers.find((entry) => entry.id === provider);
      const account: Account = {
        ...mailbox("other", known?.name ?? address.split("@")[1] ?? address, address, provider),
        id: `demo-${accounts.length}`,
      };
      accounts.push(account);
      emit({ kind: "accounts_changed" });
      return account;
    },
    "accounts.update": ({ id, ...change }: UpdateAccount): Account => {
      const account = Object.assign(find(id), change);
      emit({ kind: "accounts_changed" });
      return account;
    },
    "accounts.remove": ({ id }: { id: string }) => {
      accounts.splice(accounts.indexOf(find(id)), 1);
      emit({ kind: "accounts_changed" });
      emit({ kind: "mail_changed", account: id });
    },
    "accounts.sign_in": ({ id }: { id: string }) => {
      find(id).state = { kind: "ready" };
      emit({ kind: "accounts_changed" });
    },
    "accounts.oauth_start": () => {
      throw new CallError({ code: "oauth_not_configured" });
    },
    "accounts.oauth_cancel": () => null,
  },
};
