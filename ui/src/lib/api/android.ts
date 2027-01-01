import { onBackButtonPress } from "@tauri-apps/api/app";
import { addPluginListener, invoke, type PluginListener } from "@tauri-apps/api/core";
import type { Edges, Phone } from "./bridge";

const run = <T = void>(command: string, args?: Record<string, unknown>) => invoke<T>(`plugin:phone|${command}`, args);
const failed = (error: unknown) => console.warn("the phone refused", error);

/** The commands are in `PhonePlugin.kt` on Android and `PhonePlugin.swift` on iOS. */
export function androidPhone(): Phone {
  let back: (() => void) | null = null;
  let listening: PluginListener | undefined;
  let turn: Promise<unknown> = Promise.resolve();

  /** Android shows its own animation for leaving an app only while nobody listens. */
  async function follow() {
    if (back && !listening) listening = await onBackButtonPress(() => back?.());
    else if (!back && listening) {
      const old = listening;
      listening = undefined;
      await old.unregister();
    }
  }

  return {
    onBack(act) {
      back = act;
      turn = turn.then(follow).catch(failed);
    },
    async onEdges(listener) {
      await addPluginListener<Edges>("phone", "edges", listener);
      listener(await run<Edges>("edges"));
    },
    bars: (look) => void run("bars", look).catch(failed),
    copy: async (text, secret) => (await run<{ told: boolean }>("copy", { text, secret })).told,
    // Without a word when it fails: it comes with every touch.
    feel: (kind) => void run("feel", { kind }).catch(() => {}),
    ready: () => void run("ready").catch(failed),
    words: (words) => void run("words", words).catch(failed),
    onTapped(listener) {
      // Android only says that there is one. Fetching it makes sure that it is opened once.
      const fetch = async () => {
        const { mail } = await run<{ mail?: number }>("tapped");
        if (mail) listener(mail);
      };
      void addPluginListener("phone", "tapped", () => void fetch().catch(failed))
        .then(fetch)
        .catch(failed);
    },
    onWrite(listener) {
      const fetch = async () => {
        const { write } = await run<{ write: boolean }>("writing");
        if (write) listener();
      };
      void addPluginListener("phone", "write", () => void fetch().catch(failed))
        .then(fetch)
        .catch(failed);
    },
    onCopied: (listener) => void addPluginListener<{ mail: number }>("phone", "copied", ({ mail }) => listener(mail)).catch(failed),
    allowed: () => run("allowed"),
    askNotifications: () => run("ask_notifications"),
    allowServers: (hosts) => run("allow_servers", { hosts }).catch(failed),
    openSettings: (page) => void run("open_settings", { page }).catch(failed),
  };
}
