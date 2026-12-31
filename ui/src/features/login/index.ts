import "./login.css";
import { host } from "$lib/api";
import type { Feature } from "$lib/feature";
import { loginStatus } from "./api";
import LoginPage from "./LoginPage.svelte";
import LoginSettings from "./LoginSettings.svelte";
import { entry } from "./entry.svelte";

/** The website asks who is there. The apps run on the person's own device and need no login. */
export const login: Feature = {
  id: "login",
  async gate() {
    if (host().platform !== "web") return null;
    // Without a connection Parcel opens and says so itself.
    entry.status = await loginStatus().catch(() => "open" as const);
    return entry.status === "open" ? null : LoginPage;
  },
  settings: [
    {
      id: "login",
      name: "login.settings",
      icon: "screen",
      order: 90,
      hidden: () => host().platform !== "web",
      Body: LoginSettings,
    },
  ],
};
