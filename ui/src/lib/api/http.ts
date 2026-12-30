import { CallError, type Bridge } from "./bridge";
import type { Event } from "./types.gen";

/** The engine runs on the server that sent this page. The routes are in `crates/parcel-server`. */
export function httpBridge(): Bridge {
  return {
    platform: "web",
    async call(method, params) {
      let response: Response;
      try {
        response = await fetch("api/call", {
          method: "POST",
          headers: { "content-type": "application/json", "x-parcel": "1" },
          body: JSON.stringify({ method, params }),
        });
      } catch {
        throw new CallError({ code: "offline" });
      }
      const body: unknown = await response.json().catch(() => null);
      if (!response.ok)
        throw CallError.from(body ?? { code: response.status === 401 ? "login_needed" : "internal", detail: String(response.status) });
      return body;
    },
    listen(listener) {
      // The browser connects again by itself when the connection breaks.
      const source = new EventSource("api/events");
      source.onmessage = (message) => listener(JSON.parse(message.data as string) as Event);
      return () => source.close();
    },
    openLink(url) {
      window.open(url, "_blank", "noopener,noreferrer");
      return Promise.resolve();
    },
    saveFile(mail, file) {
      const link = document.createElement("a");
      link.href = `api/files/${mail}/${file.part}`;
      link.download = file.name;
      link.click();
      return Promise.resolve();
    },
  };
}
