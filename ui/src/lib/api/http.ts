import { CallError, type Bridge } from "./bridge";
import type { Event, LoginStatus } from "./types.gen";

/** Younger pages have just asked for the login themselves, see `features/login`. */
const FRESH = 5_000;
const LONGEST_PAUSE = 15_000;
/** A proxy says these while the server behind it is away. */
const AWAY = [502, 503, 504];

async function send(path: string, body?: unknown): Promise<Response> {
  const response = await fetch(
    path,
    body === undefined
      ? {}
      : { method: "POST", headers: { "content-type": "application/json", "x-parcel": "1" }, body: JSON.stringify(body) },
  ).catch(offline);
  if (response.ok) return response;
  const reason: unknown = await response.json().catch(() => null);
  const error = CallError.from(
    reason ?? { code: AWAY.includes(response.status) ? "offline" : "internal", detail: String(response.status) },
  );
  // The session ended while Parcel was open. A new page takes the mail off the screen and shows the login.
  if (error.code === "login_needed" && performance.now() > FRESH) location.reload();
  throw error;
}

function offline(): never {
  throw new CallError({ code: "offline" });
}

/** The login is answered by the server itself, everything else by the engine behind it. */
async function call(method: string, params: unknown): Promise<unknown> {
  const own = method.startsWith("login.");
  const response = await send(own ? `api/login/${method.slice("login.".length)}` : "api/call", own ? params : { method, params });
  return response.json().catch(offline);
}

/**
 * One stream of events for all listeners, because a browser opens only a few connections to one address.
 * A browser connects again by itself, but not after an error page, and it does not say when the login is
 * needed. So this does it, and asks the server to report everything that may have changed meanwhile.
 */
class Events {
  #listeners = new Set<(event: Event) => void>();
  #source: EventSource | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #pause = 1_000;

  listen(listener: (event: Event) => void): () => void {
    this.#listeners.add(listener);
    if (this.#listeners.size === 1) this.#open("api/events");
    return () => {
      this.#listeners.delete(listener);
      if (this.#listeners.size > 0) return;
      clearTimeout(this.#timer);
      this.#source?.close();
    };
  }

  #open(path: string): void {
    const source = (this.#source = new EventSource(path));
    source.onopen = () => (this.#pause = 1_000);
    source.onmessage = (message) => {
      const event = JSON.parse(message.data as string) as Event;
      this.#listeners.forEach((listener) => listener(event));
    };
    source.onerror = () => {
      source.close();
      this.#later();
    };
  }

  #later(): void {
    this.#timer = setTimeout(() => void this.#again(), this.#pause);
    this.#pause = Math.min(this.#pause * 2, LONGEST_PAUSE);
  }

  async #again(): Promise<void> {
    const status = (await call("login.status", {}).catch(() => null)) as LoginStatus | null;
    if (this.#listeners.size === 0) return;
    if (status === "open") this.#open("api/events?again");
    else if (status === null) this.#later();
    else location.reload();
  }
}

/** The server gives the name without anything that could disguise the kind of the file. */
const cleanName = (response: Response) =>
  decodeURIComponent(response.headers.get("content-disposition")?.split("filename*=UTF-8''")[1] ?? "");

/** The engine runs on the server that sent this page. The routes are in `crates/parcel-server`. */
export function httpBridge(): Bridge {
  const events = new Events();
  return {
    platform: "web",
    call,
    listen: (listener) => events.listen(listener),
    openLink(url) {
      window.open(url, "_blank", "noopener,noreferrer");
      return Promise.resolve();
    },
    async saveFile(mail, file) {
      // A plain link would end on an error page, or nowhere, when something goes wrong.
      const response = await send(`api/files/${mail}/${file.part}`);
      download(await response.blob().catch(offline), cleanName(response) || file.name);
      return true;
    },
    async readFile(mail, file) {
      const response = await send(`api/files/${mail}/${file.part}`);
      // The server always says "a download", so that a mail never opens as a page at its address.
      return new Blob([await response.arrayBuffer().catch(offline)], { type: file.mime });
    },
    saveData(name, data) {
      download(data, name);
      return Promise.resolve(true);
    },
  };
}

function download(data: Blob, name: string): void {
  const url = URL.createObjectURL(data);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  // The browser needs the content until it has begun to save it.
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}
