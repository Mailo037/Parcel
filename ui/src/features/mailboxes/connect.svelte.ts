import { SvelteSet } from "svelte/reactivity";
import {
  CallError,
  host,
  type Account,
  type ApiError,
  type Discovery,
  type Provider,
  type SignInKind,
  type Color,
  type Stamp,
} from "$lib/api";
import { t, type Key } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { errorText, notices } from "$lib/state/notices.svelte";
import { addAccount, cancelOauth, discover, listProviders, signInAgain, startOauth, updateAccount } from "./api";
import {
  bridgeServers,
  cleanPassword,
  domainOf,
  emptyServers,
  isAddress,
  OTHER,
  ownerOf,
  spotOf,
  toForm,
  toSettings,
  wrongServers,
  type ServerForm,
  type Spot,
} from "./connect";

/** `stuck` explains why a provider cannot be connected from here. */
export type Step = "start" | "sign_in" | "waiting" | "certificate" | "stuck" | "done";

/**
 * The way from an address to a connected mailbox, and the same way again for a mailbox whose sign-in ran out.
 * Passwords live only here and only while the sheet is open.
 */
export class Connect {
  open = $state(false);
  step = $state<Step>("start");
  /** The mailbox that signs in again. Null while a new one is added. */
  again = $state.raw<Account | null>(null);
  providers = $state.raw<Provider[]>([]);
  provider = $state.raw<Provider>(OTHER);
  kinds = $state.raw<SignInKind[]>([]);
  kind = $state<SignInKind>("password");
  address = $state("");
  userName = $state("");
  password = $state("");
  servers = $state<ServerForm>(emptyServers());
  serversOpen = $state(false);
  wrong = $state.raw<Partial<Record<Spot, string>>>({});
  /** Counts how often something was wrong. The sheet then goes to the first wrong field. */
  failed = $state(0);
  /** Says why the sheet shows other steps than a moment ago. */
  note = $state("");
  busy = $state(false);
  fingerprint = $state("");
  page = $state("");
  done = $state.raw<Account | null>(null);
  name = $state("");
  stamp = $state<Stamp>("other");
  color = $state<Color>("blue");

  #turn = 0;
  #trusted: string | undefined;
  /** The address that `servers` belongs to. The person's own changes count for every address. */
  #found = "";
  #flow: string | null = null;
  #before: ReadonlySet<string> = new Set();

  /** The servers can be seen and changed. For known providers they are right already. */
  readonly ownServers = $derived(!this.again && (this.provider.id === OTHER.id || this.kind === "bridge"));
  readonly providerName = $derived(this.provider.name || domainOf(this.address) || t("mailboxes.other"));
  /** Bridge calls the mailbox by its address, so one field is enough there. */
  readonly asksAddress = $derived(this.kind !== "bridge" || (this.userName.trim() !== "" && !isAddress(this.userName)));

  /** Listens for the end of sign-in pages. Runs once. */
  start(): void {
    host().listen((event) => {
      if (event.kind === "oauth_done" && event.flow === this.#flow) void this.#arrived(event.account);
      if (event.kind === "oauth_failed" && event.flow === this.#flow) {
        this.#flow = null;
        this.step = "sign_in";
        this.#refuse(new CallError(event.error));
      }
      if (event.kind === "accounts_changed" && this.#flow) void this.#look().catch(() => {});
    });
    // The website can miss both while its tab sleeps behind the sign-in page.
    document.addEventListener("visibilitychange", () => {
      if (document.visibilityState === "visible" && this.#flow) void this.#look().catch(() => {});
    });
    void this.load();
  }

  async load(): Promise<void> {
    if (this.providers.length > 0) return;
    try {
      this.providers = await listProviders();
      if (this.open && this.step === "start") this.wrong = {};
    } catch (error) {
      if (this.open) this.#refuse(CallError.from(error));
    }
  }

  /** Opens the sheet, with a provider picked already if there is one. */
  add(provider?: string): void {
    this.#reset();
    this.open = true;
    void this.load().then(() => {
      if (provider === OTHER.id) this.pick(OTHER);
      const known = this.providers.find((entry) => entry.id === provider);
      if (known) this.pick(known);
    });
  }

  signInAgain(account: Account): void {
    this.#reset();
    this.again = account;
    this.address = account.address;
    this.step = "sign_in";
    this.open = true;
    void this.load().then(() => this.pick(this.providers.find((entry) => entry.id === account.provider) ?? OTHER));
  }

  #reset(): void {
    this.#turn += 1;
    this.again = null;
    this.step = "start";
    this.provider = OTHER;
    this.address = "";
    this.userName = "";
    this.password = "";
    this.servers = emptyServers();
    this.serversOpen = false;
    this.wrong = {};
    this.note = "";
    this.busy = false;
    this.fingerprint = "";
    this.done = null;
    this.#trusted = undefined;
    this.#found = "";
  }

  /** Closing takes the password along at once. What was changed at the end is kept. */
  close(): void {
    this.open = false;
    this.password = "";
    this.#turn += 1;
    this.busy = false;
    this.#leavePage();
    if (this.step === "done") void this.#keep().catch((error: unknown) => notices.fail(error));
  }

  back(): void {
    this.#turn += 1;
    this.busy = false;
    this.password = "";
    this.wrong = {};
    this.note = "";
    this.step = "start";
  }

  /** Shows how to sign in to a provider. The address and the password stay if they still fit. */
  pick(provider: Provider, found?: Discovery): void {
    const kinds = found && found.sign_in.length > 0 ? found.sign_in : provider.sign_in;
    this.provider = provider;
    this.kinds = kinds;
    this.wrong = {};
    this.note = "";
    this.#trusted = undefined;
    const kind = kinds[0];
    if (!kind) {
      this.password = "";
      this.step = "stuck";
      return;
    }
    if (kind !== this.kind) this.password = "";
    this.kind = kind;
    const address = this.address.trim();
    this.servers = found?.servers ? toForm(found.servers) : kind === "bridge" ? bridgeServers() : emptyServers();
    const user = found?.servers?.user_name ?? "";
    // An empty user name means the address, so that it follows when the address is corrected.
    this.userName = kind === "bridge" ? user || address : user === address ? "" : user;
    this.#found = found ? address : "";
    this.serversOpen = found !== undefined && provider.id === OTHER.id && (!found.servers || found.unsure === true);
    if (found?.servers && found.unsure) {
      const own = (host: string) => `.${host}`.endsWith(`.${domainOf(address)}`);
      const { imap, smtp } = found.servers;
      this.note = t("mailboxes.check_server", { domain: domainOf(address), server: own(imap.host) ? smtp.host : imap.host });
    }
    this.step = "sign_in";
  }

  /** The other way to sign in, for providers that have two. */
  use(kind: SignInKind): void {
    this.kind = kind;
    this.password = "";
    this.wrong = {};
    this.note = "";
  }

  /** The person changed the servers. From now on nothing is looked up. */
  serversTouched(): void {
    this.#found = "*";
    this.#clear("servers");
  }

  #fail(wrong: Partial<Record<Spot, string>>): void {
    this.wrong = wrong;
    this.failed += 1;
  }

  #clear(...spots: Spot[]): void {
    this.wrong = Object.fromEntries(Object.entries(this.wrong).filter(([spot]) => !spots.includes(spot as Spot)));
  }

  /** An error goes away as soon as somebody works on it. */
  typed(spot: Spot): void {
    if (this.wrong[spot]) this.#clear(spot);
  }

  /** From the address to the provider. */
  async next(): Promise<void> {
    if (this.busy) return;
    if (!isAddress(this.address)) {
      this.#fail({ address: t("mailboxes.address_wrong") });
      return;
    }
    await this.#work(async (turn) => {
      const found = await discover(this.address.trim());
      if (turn === this.#turn) this.pick(this.#provider(found), found);
    });
  }

  #provider = (found: Discovery): Provider => this.providers.find((entry) => entry.id === found.provider) ?? OTHER;

  /** Checks what was typed and connects. Does nothing while the last try is still running. */
  async send(): Promise<void> {
    if (this.busy) return;
    if (this.kind === "bridge" && isAddress(this.userName)) this.address = this.userName;
    const missing = this.#missing();
    if (Object.keys(missing).length > 0) {
      this.serversOpen ||= Object.keys(missing).some((spot) => /^(imap|smtp)_/.test(spot));
      this.#fail(missing);
      return;
    }
    this.wrong = {};
    await this.#work(async (turn) => {
      if (this.again) await this.#signIn(this.again, turn);
      else await this.#add(turn);
    });
  }

  #missing(): Partial<Record<Spot, string>> {
    const wrong: Partial<Record<Spot, string>> = {};
    const bridge = this.kind === "bridge";
    // Without a lookup so far, `#add` finds the servers first.
    const settled = bridge || this.#found === "*" || this.#found === this.address.trim();
    if (!this.again) {
      if (bridge && this.userName.trim() === "") wrong.user = t("mailboxes.user_missing");
      else if (!isAddress(this.address)) wrong.address = t("mailboxes.address_wrong");
      if (this.ownServers && settled)
        for (const spot of wrongServers(this.servers))
          wrong[spot] = t(spot.endsWith("host") ? "mailboxes.host_wrong" : "mailboxes.port_wrong");
    }
    if (cleanPassword(this.password, this.kind) === "") wrong.password = t("mailboxes.password_missing");
    return wrong;
  }

  async #signIn(account: Account, turn: number): Promise<void> {
    if (account.provider === OTHER.id) await host().phone?.allowServers([]);
    await signInAgain({ id: account.id, password: cleanPassword(this.password, this.kind) });
    if (turn === this.#turn) await this.#arrived(account.id);
  }

  async #add(turn: number): Promise<void> {
    if (!(await this.#rightProvider(turn))) return;
    const servers = this.ownServers ? toSettings(this.servers, this.userName.trim() || this.address) : undefined;
    if (servers) await host().phone?.allowServers([servers.imap.host, servers.smtp.host]);
    if (turn !== this.#turn) return;
    const account = await addAccount({
      provider: this.provider.id,
      address: this.address.trim(),
      password: cleanPassword(this.password, this.kind),
      servers,
      trust_certificate: this.#trusted,
    });
    if (turn === this.#turn) await this.#arrived(account.id, account);
  }

  /** Somebody may have picked one provider and typed the address of another one. */
  async #rightProvider(turn: number): Promise<boolean> {
    const address = this.address.trim();
    const owner = ownerOf(address, this.providers);
    const other = this.provider.id === OTHER.id;
    if (this.kind === "bridge" || (other ? this.#found === "*" || this.#found === address : !owner || owner.id === this.provider.id))
      return true;
    const found = await discover(address);
    if (turn !== this.#turn) return false;
    const provider = this.#provider(found);
    const before = this.kind;
    this.pick(provider, found);
    if (provider.id !== OTHER.id) {
      if (this.step === "stuck") return false;
      if (this.kind === before) return true;
      this.note = t("mailboxes.switched", { provider: provider.name });
      return false;
    }
    if (!found.servers) this.#fail({ servers: errorText({ code: "server_unknown" }) });
    // Servers that could be made up have to be seen first.
    return found.servers !== undefined && !found.unsure;
  }

  /** The person saw the fingerprint and wants to go on. */
  async trust(): Promise<void> {
    if (this.busy) return;
    this.#trusted = this.fingerprint;
    await this.send();
  }

  distrust(): void {
    this.fingerprint = "";
    this.step = "sign_in";
    this.wrong = {};
  }

  /** Opens the sign-in page of the provider and waits for its end. */
  async openPage(): Promise<void> {
    if (this.busy) return;
    this.#before = new Set(mailboxes.all.map((account) => account.id));
    await this.#work(async (turn) => {
      const address = isAddress(this.address) ? this.address.trim() : undefined;
      const { flow, url } = await startOauth({ provider: this.provider.id, address, account: this.again?.id });
      if (turn !== this.#turn) return void cancelOauth(flow).catch(() => {});
      this.#flow = flow;
      this.page = url;
      this.step = "waiting";
      await this.showPage();
    });
  }

  /** A browser may have stopped the page from opening, or somebody closed it by mistake. */
  async showPage(): Promise<void> {
    try {
      const { openSignIn, openLink } = host();
      await (openSignIn ?? openLink)(this.page);
    } catch (error) {
      this.#fail({ form: errorText(CallError.from(error)) });
    }
  }

  stopWaiting(): void {
    this.#leavePage();
    this.wrong = {};
    this.step = "sign_in";
  }

  #leavePage(): void {
    if (this.#flow) void cancelOauth(this.#flow).catch(() => {});
    this.#flow = null;
  }

  async #look(): Promise<void> {
    await mailboxes.refresh();
    const ready = this.again
      ? this.again.state.kind === "sign_in_needed" && mailboxes.get(this.again.id)?.state.kind !== "sign_in_needed" && this.again
      : mailboxes.all.find((account) => account.provider === this.provider.id && !this.#before.has(account.id));
    if (this.#flow && ready) await this.#arrived(ready.id);
  }

  async #arrived(id: string, account?: Account): Promise<void> {
    this.#flow = null;
    this.password = "";
    await mailboxes.refresh().catch(() => {});
    const connected = mailboxes.get(id) ?? account;
    if (this.again || !connected) {
      this.open = false;
      notices.say(t("mailboxes.signed_in", { name: connected?.name ?? this.address }));
      return;
    }
    firstLoad.add(id);
    this.done = connected;
    this.name = connected.name;
    this.stamp = connected.stamp;
    this.color = connected.color;
    this.wrong = {};
    this.step = "done";
  }

  async #keep(): Promise<void> {
    const { done } = this;
    const name = this.name.trim() || done?.name;
    if (!done || (name === done.name && this.stamp === done.stamp && this.color === done.color)) return;
    await updateAccount({ id: done.id, name, stamp: this.stamp, color: this.color });
    this.done = { ...done, name: name!, stamp: this.stamp, color: this.color };
  }

  /** Keeps name, stamp and colour of the new mailbox, then closes or begins again. */
  async finish(another = false): Promise<void> {
    if (this.busy) return;
    await this.#work(async (turn) => {
      await this.#keep();
      if (turn !== this.#turn) return;
      if (another) this.add();
      else this.open = false;
    });
  }

  async #work(act: (turn: number) => Promise<void>): Promise<void> {
    const turn = ++this.#turn;
    this.busy = true;
    this.wrong = {};
    try {
      await act(turn);
    } catch (error) {
      if (turn === this.#turn) this.#refuse(CallError.from(error));
    } finally {
      if (turn === this.#turn) this.busy = false;
    }
  }

  /** Shows an error where the person can do something about it. */
  #refuse(error: CallError): void {
    const { code, detail } = error;
    // A second question about the certificate that was trusted a moment ago would never end. Known providers have
    // certificates in order, so a strange one is somebody in between and there is nothing to agree to.
    if (code === "certificate_untrusted" && detail && detail !== this.#trusted && this.ownServers) {
      this.fingerprint = detail;
      this.step = "certificate";
      return;
    }
    if (this.step === "certificate") this.step = "sign_in";
    if (code === "app_password_needed" && this.kind !== "app_password") {
      this.kind = "app_password";
      this.password = "";
      this.note = errorText(error);
      return;
    }
    const spot = this.step === "sign_in" && this.kind !== "oauth" ? spotOf(code, this.ownServers) : "form";
    if (spot === "servers") this.serversOpen = true;
    this.#fail({ [spot]: failText(error) });
  }
}

export const connect = new Connect();
/** Mailboxes that were connected a moment ago. Until they are ready, the list says that their mail is on the way. */
export const firstLoad = new SvelteSet<string>();

/** Bridge runs where the engine runs. On the website that is the server, not the computer in front of the person. */
export const failText = (error: Pick<ApiError, "code">): string =>
  error.code === "bridge_not_running" && host().platform === "web" ? t("mailboxes.bridge_silent_server") : errorText(error);

/** The sentence under a provider's name that says how it is connected. */
export function howTo(provider: Provider): string {
  if (provider.id === OTHER.id) return t("mailboxes.how_other");
  const kind = provider.sign_in[0];
  return kind ? t(`mailboxes.how_${kind}` as Key, { provider: provider.name }) : t("mailboxes.how_none");
}
