import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CallError, host, use, type Account, type Event, type Provider } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { cleanPassword, inGroups, isAddress, ownerOf, spotOf, toSettings, withSecurity, wrongServers } from "./connect";
import { Connect } from "./connect.svelte";

const provider = (id: string, sign_in: Provider["sign_in"], more: Partial<Provider> = {}): Provider => ({
  id,
  name: id.toUpperCase(),
  featured: true,
  sign_in,
  domains: [`${id}.example`],
  imap_off_by_default: false,
  ...more,
});
const providers = [
  provider("gmail", ["app_password"]),
  provider("gmx", ["password", "app_password"]),
  provider("outlook", ["oauth"]),
  provider("proton", ["bridge"]),
  provider("tuta", []),
];
const account = (id: string, more: Partial<Account> = {}): Account => ({
  id,
  name: "Studio",
  address: "me@x.example",
  sender_name: "",
  provider: "other",
  stamp: "studio",
  color: "violet",
  state: { kind: "ready" },
  unread: 0,
  ...more,
});

describe("addresses and servers", () => {
  it("knows an address and the provider behind it", () => {
    expect(isAddress(" me@mail.x.example ")).toBe(true);
    for (const text of ["", "me", "me@", "me@x", "me@x.", "a b@x.example", "me@@x.example"]) expect(isAddress(text), text).toBe(false);
    expect(ownerOf("Me@GMX.example", providers)?.id).toBe("gmx");
    expect(ownerOf("me@mail.gmx.example", providers)?.id).toBe("gmx");
    expect(ownerOf("me@notgmx.example", providers)).toBeUndefined();
  });

  it("moves the port along with the encryption, but not one that the person chose", () => {
    const entry = { host: "imap.x.example", port: "993", security: "tls" as const };
    expect(withSecurity("imap", entry, "starttls").port).toBe("143");
    expect(withSecurity("imap", { ...entry, port: "1143" }, "starttls").port).toBe("1143");
    expect(withSecurity("smtp", { ...entry, port: "" }, "tls").port).toBe("465");
  });

  it("finds hosts and ports that cannot work", () => {
    const good = { host: "imap.x.example", port: "993", security: "tls" as const };
    expect(wrongServers({ imap: good, smtp: good })).toEqual([]);
    expect(wrongServers({ imap: { ...good, host: "" }, smtp: { ...good, port: "70000" } })).toEqual(["imap_host", "smtp_port"]);
    expect(wrongServers({ imap: { ...good, host: "https://x.example" }, smtp: { ...good, port: "a" } })).toEqual([
      "imap_host",
      "smtp_port",
    ]);
  });

  it("never leaves a connection to another computer without encryption", () => {
    const entry = { host: "imap.x.example", port: "143", security: "none" as const };
    const settings = toSettings({ imap: entry, smtp: { ...entry, host: "127.0.0.1" } }, " me ");
    expect(settings.imap.security).toBe("starttls");
    expect(settings.smtp.security).toBe("none");
    expect(settings.user_name).toBe("me");
  });

  it("puts errors where the person can change something", () => {
    expect(spotOf("sign_in_failed", true)).toBe("password");
    expect(spotOf("already_connected", true)).toBe("address");
    expect(spotOf("server_unreachable", true)).toBe("servers");
    expect(spotOf("server_unreachable", false)).toBe("form");
  });

  it("takes the gaps out of an app password only", () => {
    expect(cleanPassword("abcd efgh\u00a0ijkl mnop ", "app_password")).toBe("abcdefghijklmnop");
    expect(cleanPassword(" my pass ", "password")).toBe(" my pass ");
  });

  it("groups a fingerprint", () => expect(inGroups("5f2b9c04d7")).toEqual(["5F2B", "9C04", "D7"]));
});

describe("connecting a mailbox", () => {
  let calls: { method: string; params: Record<string, unknown> }[];
  let answers: Record<string, (params: never) => unknown>;
  let listeners: ((event: Event) => void)[];
  let opened: string[];
  let connect: Connect;
  let accounts: Account[];

  const last = (method: string) => calls.findLast((call) => call.method === method)?.params;
  const fail = (code: string, detail?: string) => () => {
    throw new CallError({ code: code as "internal", detail });
  };

  beforeEach(async () => {
    calls = [];
    listeners = [];
    opened = [];
    accounts = [];
    answers = {
      "accounts.list": () => accounts,
      "mail.counts": () => [],
      "accounts.providers": () => providers,
      "accounts.discover": () => ({ provider: "other", sign_in: ["password"] }),
      "accounts.add": ({ address, provider }: { address: string; provider: string }) => {
        const added = account("new", { address, provider });
        accounts = [...accounts, added];
        return added;
      },
      "accounts.sign_in": () => null,
      "accounts.update": () => null,
      "accounts.oauth_start": () => ({ flow: "f1", url: "https://login.x.example" }),
      "accounts.oauth_cancel": () => null,
    };
    use({
      platform: "windows",
      call: async (method, params) => {
        calls.push({ method, params: params as Record<string, unknown> });
        return answers[method]!(params as never);
      },
      listen: (listener) => {
        listeners.push(listener);
        return () => {};
      },
      openLink: async (url) => void opened.push(url),
      saveFile: () => Promise.resolve(true),
      readFile: () => Promise.resolve(new Blob()),
      saveData: () => Promise.resolve(true),
    });
    mailboxes.all = [];
    connect = new Connect();
    connect.start();
    await connect.load();
  });
  afterEach(() => vi.restoreAllMocks());

  const at = async (id: string) => {
    connect.add(id);
    await vi.waitFor(() => expect(connect.step).not.toBe("start"));
  };

  it("goes from the address to the steps of its provider and on to a connected mailbox", async () => {
    answers["accounts.discover"] = () => ({ provider: "gmail", sign_in: ["app_password"] });
    connect.add();
    connect.address = "me@gmail.example";
    await connect.next();
    expect([connect.step, connect.kind, connect.provider.id]).toEqual(["sign_in", "app_password", "gmail"]);
    connect.password = "abcd efgh ijkl mnop";
    await connect.send();
    expect(last("accounts.add")).toEqual({ provider: "gmail", address: "me@gmail.example", password: "abcdefghijklmnop" });
    expect(connect.step).toBe("done");
    expect(connect.password).toBe("");
  });

  it("asks for a whole address and a password before it calls anybody", async () => {
    connect.add();
    connect.address = "me";
    await connect.next();
    expect(connect.wrong.address).toBeTruthy();
    await at("gmx");
    await connect.send();
    expect(Object.keys(connect.wrong)).toEqual(["address", "password"]);
    expect(last("accounts.add")).toBeUndefined();
  });

  it("is sent only once", async () => {
    let finish!: (value: unknown) => void;
    answers["accounts.add"] = () => new Promise((done) => (finish = done));
    await at("gmx");
    connect.address = "me@gmx.example";
    connect.password = "secret";
    const first = connect.send();
    await connect.send();
    expect(connect.busy).toBe(true);
    await vi.waitFor(() => expect(finish).toBeDefined());
    finish(account("new"));
    await first;
    expect(calls.filter((call) => call.method === "accounts.add")).toHaveLength(1);
    expect(connect.busy).toBe(false);
  });

  it("shows servers that somebody in the network could have made up before the password goes there", async () => {
    const at = (host: string) => ({ host, port: 993, security: "tls" });
    const servers = { imap: at("imap.x.example"), smtp: at("mail.y.example"), user_name: "me@x.example" };
    answers["accounts.discover"] = () => ({ provider: "other", sign_in: ["password"], servers, unsure: true });
    connect.add("other");
    await vi.waitFor(() => expect(connect.step).toBe("sign_in"));
    connect.address = "me@x.example";
    connect.password = "secret";
    await connect.send();
    expect(last("accounts.add")).toBeUndefined();
    expect(connect.serversOpen).toBe(true);
    expect(connect.note).toContain("mail.y.example");
    await connect.send();
    expect(last("accounts.add")).toMatchObject({ servers });
  });

  it("asks about a strange certificate only at servers of the person's own", async () => {
    answers["accounts.add"] = fail("certificate_untrusted", "ab");
    await at("gmx");
    connect.address = "me@gmx.example";
    connect.password = "secret";
    await connect.send();
    expect(connect.step).toBe("sign_in");
    expect(connect.wrong.form).toBeTruthy();
  });

  it("opens the servers when nothing was found and sends what the person enters", async () => {
    await at("other");
    connect.address = "me@x.example";
    connect.password = "secret";
    await connect.send();
    expect(connect.serversOpen).toBe(true);
    expect(connect.wrong.servers).toBeTruthy();
    await connect.send();
    expect(Object.keys(connect.wrong)).toEqual(["imap_host", "smtp_host"]);
    connect.servers.imap.host = "imap.x.example";
    connect.servers.smtp.host = "smtp.x.example";
    const failed = connect.failed;
    connect.serversTouched();
    connect.typed("imap_host");
    expect(connect.failed, "the keyboard stays where somebody types").toBe(failed);
    await connect.send();
    expect(last("accounts.add")).toMatchObject({
      servers: { imap: { host: "imap.x.example", port: 993, security: "tls" }, user_name: "me@x.example" },
    });
    expect(connect.step).toBe("done");
  });

  it("moves to the right provider when the address belongs to another one", async () => {
    answers["accounts.discover"] = () => ({ provider: "gmail", sign_in: ["app_password"] });
    await at("other");
    connect.address = "me@gmail.example";
    connect.password = "secret";
    await connect.send();
    expect([connect.provider.id, connect.kind, connect.password]).toEqual(["gmail", "app_password", ""]);
    expect(connect.note).not.toBe("");
    expect(last("accounts.add")).toBeUndefined();
  });

  it("asks before it trusts a certificate, and asks only once", async () => {
    answers["accounts.add"] = fail("certificate_untrusted", "abcd");
    await at("proton");
    connect.userName = "me@proton.example";
    connect.password = "from-bridge";
    await connect.send();
    expect([connect.step, connect.fingerprint]).toEqual(["certificate", "abcd"]);
    expect(last("accounts.add")).not.toHaveProperty("trust_certificate", "abcd");
    await connect.trust();
    expect(last("accounts.add")).toMatchObject({
      trust_certificate: "abcd",
      address: "me@proton.example",
      servers: { imap: { host: "127.0.0.1", port: 1143, security: "starttls" } },
    });
    expect(connect.step).toBe("sign_in");
    expect(connect.wrong).not.toEqual({});
  });

  it("switches to the app password steps when the provider wants one", async () => {
    answers["accounts.add"] = fail("app_password_needed");
    await at("gmx");
    connect.address = "me@gmx.example";
    connect.password = "secret";
    await connect.send();
    expect([connect.kind, connect.password]).toEqual(["app_password", ""]);
    expect(connect.note).not.toBe("");
  });

  it("follows the sign-in page to its end", async () => {
    await at("outlook");
    await connect.openPage();
    expect([connect.step, opened]).toEqual(["waiting", ["https://login.x.example"]]);
    listeners.forEach((tell) => tell({ kind: "oauth_failed", flow: "another", error: { code: "oauth_failed" } }));
    expect(connect.step).toBe("waiting");
    accounts = [account("new", { provider: "outlook" })];
    listeners.forEach((tell) => tell({ kind: "oauth_done", flow: "f1", account: "new" }));
    await vi.waitFor(() => expect(connect.step).toBe("done"));
  });

  it("opens the sign-in page inside of Parcel where a browser would stop it", async () => {
    const inside: string[] = [];
    const before = host();
    use({ ...before, openSignIn: async (url) => void inside.push(url) });
    await at("outlook");
    await connect.openPage();
    use(before);
    expect([connect.step, inside, opened]).toEqual(["waiting", ["https://login.x.example"], []]);
  });

  it("goes back when the sign-in page fails, and cancels it when the sheet closes", async () => {
    await at("outlook");
    await connect.openPage();
    listeners.forEach((tell) => tell({ kind: "oauth_failed", flow: "f1", error: { code: "oauth_cancelled" } }));
    expect(connect.step).toBe("sign_in");
    expect(connect.wrong.form).toBeTruthy();
    await connect.openPage();
    connect.close();
    expect(last("accounts.oauth_cancel")).toEqual({ flow: "f1" });
  });

  it("notices a finished sign-in page although the event got lost", async () => {
    await at("outlook");
    await connect.openPage();
    accounts = [account("new", { provider: "outlook" })];
    document.dispatchEvent(new globalThis.Event("visibilitychange"));
    await vi.waitFor(() => expect(connect.step).toBe("done"));
  });

  it("explains a provider that lets nobody in", async () => {
    await at("tuta");
    expect(connect.step).toBe("stuck");
  });

  it("forgets the password and late answers when it closes", async () => {
    let finish!: (value: unknown) => void;
    answers["accounts.add"] = () => new Promise((done) => (finish = done));
    await at("gmx");
    connect.address = "me@gmx.example";
    connect.password = "secret";
    const sending = connect.send();
    await vi.waitFor(() => expect(finish).toBeDefined());
    connect.close();
    expect(connect.password).toBe("");
    finish(account("new"));
    await sending;
    expect(connect.step).toBe("sign_in");
  });

  it("signs in again with nothing but the new password", async () => {
    connect.signInAgain(account("old", { provider: "gmail", address: "me@gmail.example", state: { kind: "sign_in_needed" } }));
    await vi.waitFor(() => expect(connect.kind).toBe("app_password"));
    connect.password = "abcd efgh";
    await connect.send();
    expect(last("accounts.sign_in")).toEqual({ id: "old", password: "abcdefgh" });
    expect(connect.open).toBe(false);
  });

  it("keeps the new name when the sheet is closed at the end", async () => {
    await at("gmx");
    connect.address = "me@gmx.example";
    connect.password = "secret";
    await connect.send();
    connect.name = "Family";
    connect.close();
    expect(last("accounts.update")).toMatchObject({ id: "new", name: "Family" });
  });
});
