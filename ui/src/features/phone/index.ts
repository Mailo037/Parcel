import "./phone.css";
import type { Feature } from "$lib/feature";
import { access } from "./access.svelte";
import PhoneSettings from "./PhoneSettings.svelte";

/** Notifications for new mail and what Android wants to be asked. Does nothing outside of the Android app. */
export const phone: Feature = {
  id: "phone",
  start: () => access.start(),
  Settings: PhoneSettings,
};
