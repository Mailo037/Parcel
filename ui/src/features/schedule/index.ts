import "./schedule.css";
import type { Feature } from "$lib/feature";
import { t } from "$lib/i18n";
import { prefs } from "$lib/state/prefs.svelte";
import Folder from "./Folder.svelte";
import Layers from "./Layers.svelte";
import { outbox } from "./outbox.svelte";
import { whenInText } from "./times";

export { when } from "./when.svelte";
export { whenInText, whenLabel } from "./times";

/** Below the title on the phone. */
function status(account: string | null): string {
  const { planned } = outbox.of(account);
  const next = planned.find((mail) => mail.state.kind === "waiting");
  if (planned.length === 0) return t("schedule.nothing");
  if (!next || prefs.density === "compact") return t("schedule.planned", { n: planned.length });
  return t("schedule.next_leaves", { when: whenInText(next.send_at, outbox.now) });
}

export const schedule: Feature = {
  id: "schedule",
  start: () => outbox.start(),
  Layers,
  folders: [
    {
      id: "scheduled",
      name: "folder.scheduled",
      icon: "planned",
      order: 30,
      tab: true,
      count: (account) => outbox.of(account).planned.length,
      empty: "empty.scheduled",
      List: Folder,
      status,
    },
  ],
};
