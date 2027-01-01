import type {
  Account,
  AccountState,
  AddAccount,
  Discovery,
  ErrorCode,
  OauthStart,
  Provider,
  SignInAgain,
  Color,
  Stamp,
  UpdateAccount,
} from "$lib/api";
import { CallError } from "$lib/api";
import { COLORS } from "$lib/ui/stamps";
import { emit, type Demo } from "$lib/api/demo";

/**
 * `?empty` starts without mailboxes, `?loading` with one whose first download runs, `?offline` without a connection,
 * `?trouble` with a mailbox that needs a new sign-in and one that fails, `?unregistered` without a sign-in page for Outlook.
 */
const look = new URLSearchParams(location.search);
const phone = look.get("platform") === "android" || look.get("platform") === "ios";

const mailbox = (id: Stamp, color: Color, name: string, address: string, provider: string, trouble?: AccountState): Account => ({
  id,
  name,
  address,
  sender_name: "Mara Lindholm",
  provider,
  stamp: id,
  color,
  state: look.has("offline") ? { kind: "offline" } : look.has("trouble") && trouble ? trouble : { kind: "ready" },
  unread: 0,
});

/** The mailboxes that the sample mail belongs to. */
export const samples: Account[] = [
  mailbox("home", "blue", "Personal", "mara.l@gmail.example", "gmail"),
  mailbox("private", "teal", "Private", "mara.lindholm@proton.example", "proton", { kind: "failed", code: "bridge_not_running" }),
  mailbox("studio", "violet", "Studio", "hello@lindholm.example", "other"),
  mailbox("club", "orange", "Rowing club", "mara.rowing@outlook.example", "outlook", { kind: "sign_in_needed" }),
];

export const accounts: Account[] = look.has("empty")
  ? []
  : look.has("loading")
    ? [{ ...samples[0]!, id: "loading", state: { kind: "syncing" } }]
    : [...samples];

/** Runs when a new mailbox has loaded. The mail part of the demo puts its first mail in. */
export const onLoaded: ((account: Account) => void)[] = [];

const known = (id: string, name: string, featured: boolean, sign_in: Provider["sign_in"], more: Partial<Provider> = {}): Provider => ({
  id,
  name,
  featured,
  sign_in,
  domains: [`${id}.example`],
  help_url: `https://help.${id}.example/mail-apps`,
  imap_off_by_default: false,
  ...more,
});

const providers: Provider[] = [
  known("gmail", "Gmail", true, ["app_password"], { app_password_url: "https://account.gmail.example/apppasswords" }),
  known("outlook", "Outlook", true, look.has("unregistered") ? [] : ["oauth"]),
  known("icloud", "iCloud Mail", true, ["app_password"], { app_password_url: "https://account.icloud.example" }),
  known("proton", "Proton Mail", true, phone ? [] : ["bridge"]),
  known("gmx", "GMX", true, ["password", "app_password"], { imap_off_by_default: true }),
  known("posteo", "Posteo", false, ["app_password"], { app_password_url: "https://posteo.example/settings" }),
  known("tuta", "Tuta", false, []),
];

/** These words in the address or the password show what happens when it goes wrong. */
const FAILS: [string, ErrorCode][] = [
  ["wrong", "sign_in_failed"],
  ["apppass", "app_password_needed"],
  ["noimap", "imap_disabled"],
  ["noserver", "server_unreachable"],
  ["nobridge", "bridge_not_running"],
];
const FINGERPRINT = "5f2b9c04d7e81a3366c0be19f47d20a8913be5cc0274fd618ab39e10576cd482";

const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

async function check(words: string, trusted?: string): Promise<void> {
  await wait(words.includes("slow") ? 3000 : 500);
  const fail = FAILS.find(([word]) => words.includes(word));
  if (fail) throw new CallError({ code: fail[1] });
  if (words.includes("cert") && trusted !== FINGERPRINT) throw new CallError({ code: "certificate_untrusted", detail: FINGERPRINT });
}

const find = (id: string): Account => {
  const account = accounts.find((entry) => entry.id === id);
  if (!account) throw new CallError({ code: "not_found" });
  return account;
};

let added = 0;
function connect(provider: string, address: string): Account {
  if (accounts.some((entry) => entry.address === address)) throw new CallError({ code: "already_connected" });
  const name = providers.find((entry) => entry.id === provider)?.name ?? address.split("@")[1] ?? address;
  const free = samples.map((entry) => entry.stamp).find((stamp) => !accounts.some((entry) => entry.stamp === stamp)) ?? "other";
  const color = COLORS.find((one) => !accounts.some((entry) => entry.color === one)) ?? "blue";
  const account: Account = { ...mailbox(free, color, name, address, provider), id: `demo-${(added += 1)}`, state: { kind: "syncing" } };
  accounts.push(account);
  emit({ kind: "accounts_changed" });
  setTimeout(() => {
    account.state = { kind: "ready" };
    onLoaded.forEach((tell) => tell(account));
    emit({ kind: "accounts_changed" });
  }, 6000);
  return account;
}

function signedIn(id: string): void {
  find(id).state = { kind: "ready" };
  emit({ kind: "accounts_changed" });
}

const flows = new Map<string, ReturnType<typeof setTimeout>>();

export const demo: Demo = {
  calls: {
    "accounts.list": () => accounts,
    "accounts.providers": () => providers,
    "accounts.discover": async ({ address }: { address: string }): Promise<Discovery> => {
      await wait(300);
      const domain = address.split("@")[1] ?? "";
      const provider = providers.find((entry) => entry.domains.includes(domain));
      if (provider) return { provider: provider.id, sign_in: provider.sign_in };
      if (domain.includes("unknown")) return { provider: "other", sign_in: ["password"] };
      return {
        provider: "other",
        sign_in: ["password"],
        servers: {
          imap: { host: `imap.${domain}`, port: 993, security: "tls" },
          smtp: { host: `smtp.${domain}`, port: 465, security: "tls" },
          user_name: address,
        },
      };
    },
    "accounts.add": async ({ provider, address, password, trust_certificate }: AddAccount): Promise<Account> => {
      await check(`${address} ${password}`, trust_certificate);
      return connect(provider, address);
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
    "accounts.sign_in": async ({ id, password }: SignInAgain) => {
      await check(password);
      signedIn(id);
    },
    "accounts.oauth_start": ({ provider, address = "", account }: OauthStart) => {
      const flow = `flow-${flows.size + 1}`;
      const end = () => {
        if (address.includes("wrong")) return emit({ kind: "oauth_failed", flow, error: { code: "oauth_failed" } });
        if (account) signedIn(account);
        emit({ kind: "oauth_done", flow, account: account ?? connect(provider, address || `mara@${provider}.example`).id });
      };
      flows.set(flow, setTimeout(end, 3000));
      return { flow, url: `https://login.${provider}.example/authorize` };
    },
    "accounts.oauth_cancel": ({ flow }: { flow: string }) => clearTimeout(flows.get(flow)),
  },
};
