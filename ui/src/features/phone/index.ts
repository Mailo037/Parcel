import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import { access } from "./access.svelte";
import NotificationPage from "./NotificationPage.svelte";

/** Notifications for new mail and what the phone wants to be asked. Does nothing outside of the Android and iOS apps. */
export const phone: Feature = {
  id: "phone",
  start: () => access.start(),
  settings: [
    {
      id: "notifications",
      name: "phone.notifications",
      icon: "bell",
      order: 50,
      value: () => (access.now?.notifications === "on" ? "" : t("phone.notifications_off")),
      finds: () => [t("phone.notifications"), t("phone.on_time")],
      hidden: () => access.now === null,
      Body: NotificationPage,
    },
  ],
};
