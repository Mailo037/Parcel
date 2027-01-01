import type { Bridge } from "../bridge";
import { CallError } from "../bridge";
import { demoPhone } from "./phone";
import type { Event } from "../types.gen";

export type DemoCall = (params: never) => unknown;
export interface Demo {
  /** Answers by method name, for example `mail.list`. */
  calls: Record<string, DemoCall>;
}

const listeners = new Set<(event: Event) => void>();

/** For the demo files of features: tells the interface about a change, as the real engine would. */
export const emit = (event: Event): void => listeners.forEach((listener) => listener(event));

const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

/**
 * A pretended mail engine in the browser. It answers the same calls as the real one, from memory.
 * A feature that needs sample answers puts them into its own `demo.ts` and exports `demo`.
 */
export async function demoBridge(): Promise<Bridge> {
  const files = import.meta.glob<{ demo: Demo }>("/src/features/*/demo.ts");
  const parts = await Promise.all(Object.values(files).map((load) => load()));
  const calls = Object.assign({}, ...parts.map((part) => part.demo.calls)) as Record<string, DemoCall>;
  const words = new URLSearchParams(location.search);
  const platform = words.get("platform");
  const phone = platform === "android" || platform === "ios";
  const app = phone || platform === "windows" || platform === "macos" || platform === "linux";
  return {
    platform: app ? platform : "web",
    async call(method, params) {
      const answer = calls[method];
      if (!answer) throw new CallError({ code: "not_found", detail: `the demo has no ${method}` });
      await wait(20);
      if (words.has("broken")) throw new CallError({ code: "storage" });
      // A real engine never hands out its own objects either.
      return structuredClone(await answer(params as never)) ?? null;
    },
    listen(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    openLink(url) {
      // Sample addresses lead nowhere, so no empty tab opens for them.
      if (/^(mailto:|tel:)|^https?:\/\/[^/]*\.example(\/|$)/i.test(url)) return Promise.resolve();
      window.open(url, "_blank", "noopener,noreferrer");
      return Promise.resolve();
    },
    saveFile: () => wait(200).then(() => true),
    saveData: () => wait(200).then(() => true),
    openFile: app ? () => wait(200) : undefined,
    // The demo keeps no content, so every picture is the same landscape.
    readFile: (_, file) =>
      wait(150).then(() =>
        file.kind === "image"
          ? new Blob([LANDSCAPE], { type: "image/svg+xml" })
          : new Blob(["Shelf: 180 x 40 cm, oak, two brackets.\n"], { type: "text/plain" }),
      ),
    installUpdate: app ? () => wait(400).then(() => true) : undefined,
    window: platform === "windows" ? { minimize() {}, toggleMaximize() {}, close() {} } : undefined,
    phone: phone ? demoPhone(platform === "ios") : undefined,
  };
}

const LANDSCAPE =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 200"><rect width="320" height="200" fill="#9cc8e8"/>' +
  '<circle cx="250" cy="50" r="22" fill="#fff6d0"/><path d="M0 200 110 80l70 70 50-40 90 90z" fill="#3c7a5a"/></svg>';
