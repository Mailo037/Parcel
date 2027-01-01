import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import { androidPhone } from "./android";
import type { Bridge, Platform } from "./bridge";
import type { Event } from "./types.gen";

/** The engine runs inside the same app. The commands are in `native/src/lib.rs`. */
export async function nativeBridge(): Promise<Bridge> {
  const platform = await invoke<Platform>("platform");
  const frame = getCurrentWindow();
  if (platform === "ios") keepSize();
  return {
    platform,
    call: (method, params) => invoke("call", { call: { method, params } }),
    listen(listener) {
      const stop = listen<Event>("parcel", (event) => listener(event.payload));
      return () => void stop.then((off) => off());
    },
    openLink: (url) => openUrl(url),
    openSignIn: platform === "ios" ? (url) => invoke("plugin:phone|sign_in", { url }) : undefined,
    saveFile: (mail, file) => invoke("save_file", { mail, part: file.part }),
    openFile: (mail, file) => invoke("open_file", { mail, part: file.part }),
    readFile: async (mail, file) => new Blob([await invoke<ArrayBuffer>("read_file", { mail, part: file.part })], { type: file.mime }),
    // A header carries only plain letters, so the name goes as JSON with every other one escaped.
    saveData: async (name, data) => invoke("save_data", new Uint8Array(await data.arrayBuffer()), { headers: { name: asciiJson(name) } }),
    drawn: (theme) => void invoke("drawn", { dark: theme === "dark" }),
    // Linux and macOS put their own frame around the window.
    window:
      platform === "windows"
        ? {
            minimize: () => void frame.minimize(),
            toggleMaximize: () => void frame.toggleMaximize(),
            close: () => void frame.close(),
            watchMaximized(listener) {
              const tell = () => void frame.isMaximized().then(listener);
              tell();
              addEventListener("resize", tell);
              return () => removeEventListener("resize", tell);
            },
          }
        : undefined,
    installUpdate:
      platform === "windows" || platform === "android" || platform === "ios"
        ? async () => (await invoke<{ started: boolean }>("install_update")).started
        : undefined,
    phone: platform === "android" || platform === "ios" ? androidPhone() : undefined,
  };
}

/** iOS makes the page larger when a field with small letters gets the focus, and leaves it that way. */
function keepSize(): void {
  const meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
  if (meta) meta.content += ", maximum-scale=1";
}

const asciiJson = (text: string) =>
  JSON.stringify(text).replace(/[^\x20-\x7e]/g, (char) => `\\u${char.charCodeAt(0).toString(16).padStart(4, "0")}`);
