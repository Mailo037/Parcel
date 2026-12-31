import type { Allowed, Phone } from "../bridge";

/** A pretended Android phone. Escape already does what the back button does. */
export function demoPhone(): Phone {
  const allowed: Allowed = { notifications: "ask", onTime: false };
  return {
    onBack() {},
    onEdges(listener) {
      listener({ top: 32, right: 0, bottom: 24, left: 0 });
      return Promise.resolve();
    },
    bars() {},
    feel() {},
    copy: (text) => navigator.clipboard.writeText(text).then(() => false),
    ready() {},
    words() {},
    onTapped() {},
    onWrite() {},
    onCopied() {},
    allowed: () => Promise.resolve({ ...allowed }),
    askNotifications() {
      allowed.notifications = "on";
      return Promise.resolve({ ...allowed });
    },
    allowServers: () => Promise.resolve(),
    openSettings(page) {
      if (page === "on_time") allowed.onTime = true;
    },
  };
}
