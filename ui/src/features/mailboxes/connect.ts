import type { Endpoint, ErrorCode, Provider, Security, ServerSettings, SignInKind } from "$lib/api";

/** Stands for every mailbox that no entry of `accounts.providers` describes. */
export const OTHER: Provider = { id: "other", name: "", featured: false, sign_in: ["password"], domains: [], imap_off_by_default: false };

/** The places of the sheet where an error can stand. */
export type Spot = "address" | "user" | "password" | "imap_host" | "imap_port" | "smtp_host" | "smtp_port" | "servers" | "form";

/** What the person types about a server. The port stays a text until it is sent. */
export interface ServerEntry {
  host: string;
  port: string;
  security: Security;
}
export interface ServerForm {
  imap: ServerEntry;
  smtp: ServerEntry;
}

export const domainOf = (address: string): string =>
  address
    .slice(address.lastIndexOf("@") + 1)
    .trim()
    .toLowerCase();
export const isAddress = (text: string): boolean => /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/.test(text.trim());

/** The known provider that an address belongs to, also for endings such as `mail.x.example`. */
export function ownerOf(address: string, providers: readonly Provider[]): Provider | undefined {
  const domain = domainOf(address);
  return providers.find((provider) => provider.domains.some((ending) => domain === ending || domain.endsWith(`.${ending}`)));
}

/** Only here a connection may stay without encryption. The engine has the same rule. */
export const isThisComputer = (host: string): boolean => /^(localhost|127(\.\d{1,3}){3}|::1)$/i.test(host.trim());

const PORTS: Record<keyof ServerForm, Record<Security, string>> = {
  imap: { tls: "993", starttls: "143", none: "143" },
  smtp: { tls: "465", starttls: "587", none: "25" },
};

/** Another way of encryption has another usual port. A port that the person chose stays. */
export function withSecurity(protocol: keyof ServerForm, entry: ServerEntry, security: Security): ServerEntry {
  const usual = Object.values(PORTS[protocol]).includes(entry.port.trim()) || entry.port.trim() === "";
  return { ...entry, security, port: usual ? PORTS[protocol][security] : entry.port };
}

export const emptyServers = (): ServerForm => ({
  imap: { host: "", port: PORTS.imap.tls, security: "tls" },
  smtp: { host: "", port: PORTS.smtp.tls, security: "tls" },
});

/** Where Proton Mail Bridge listens unless somebody changed it. */
export const bridgeServers = (): ServerForm => ({
  imap: { host: "127.0.0.1", port: "1143", security: "starttls" },
  smtp: { host: "127.0.0.1", port: "1025", security: "starttls" },
});

export const toForm = (servers: ServerSettings): ServerForm => {
  const entry = ({ host, port, security }: Endpoint): ServerEntry => ({ host, port: String(port), security });
  return { imap: entry(servers.imap), smtp: entry(servers.smtp) };
};

/** The fields that nobody could connect with. */
export function wrongServers(form: ServerForm): Spot[] {
  const wrong: Spot[] = [];
  for (const protocol of ["imap", "smtp"] as const) {
    const { host, port } = form[protocol];
    if (!/^[^\s/@]+$/.test(host.trim())) wrong.push(`${protocol}_host`);
    if (!/^\d{1,5}$/.test(port.trim()) || Number(port) < 1 || Number(port) > 65535) wrong.push(`${protocol}_port`);
  }
  return wrong;
}

export function toSettings(form: ServerForm, userName: string): ServerSettings {
  const endpoint = ({ host, port, security }: ServerEntry): Endpoint => ({
    host: host.trim(),
    port: Number(port),
    // The choice is gone from the screen as soon as the host is another computer.
    security: security === "none" && !isThisComputer(host) ? "starttls" : security,
  });
  return { imap: endpoint(form.imap), smtp: endpoint(form.smtp), user_name: userName.trim() };
}

/** Errors stand below the field that the person has to change. `ownServers` means that the servers can be edited. */
export function spotOf(code: ErrorCode, ownServers: boolean): Spot {
  switch (code) {
    case "already_connected":
      return "address";
    case "sign_in_failed":
    case "app_password_needed":
      return "password";
    case "server_unknown":
    case "server_unreachable":
    case "timeout":
    case "tls_failed":
    case "bridge_not_running":
      return ownServers ? "servers" : "form";
    default:
      return "form";
  }
}

/** Providers show app passwords in groups. The gaps do not belong to them. A normal password stays as it was typed. */
export const cleanPassword = (password: string, kind: SignInKind): string =>
  kind === "app_password" ? password.replace(/\s+/g, "") : password;

/** A fingerprint that can be compared by eye: 16 groups of four. */
export const inGroups = (fingerprint: string): string[] =>
  fingerprint
    .replace(/[^0-9a-f]/gi, "")
    .toUpperCase()
    .match(/.{1,4}/g) ?? [];
