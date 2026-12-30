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
  return {
    platform,
    call: (method, params) => invoke("call", { call: { method, params } }),
    listen(listener) {
      const stop = listen<Event>("parcel", (event) => listener(event.payload));
      return () => void stop.then((off) => off());
    },
    openLink: (url) => openUrl(url),
    saveFile: (mail, file) => invoke("save_file", { mail, part: file.part }),
    window:
      platform === "android"
        ? undefined
        : {
            minimize: () => void frame.minimize(),
            toggleMaximize: () => void frame.toggleMaximize(),
            close: () => void frame.close(),
          },
    phone: platform === "android" ? androidPhone() : undefined,
  };
}
