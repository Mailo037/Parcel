<script lang="ts">
  import type { Planned } from "$lib/api";
  import { t } from "$lib/i18n";
  import { errorText } from "$lib/state/notices.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import type { IconName } from "$lib/ui/icons";
  import { outbox } from "./outbox.svelte";
  import { whenInText } from "./times";

  /** What is going on with an open mail. Nothing at all when it just waits for its time. */
  let { mail }: { mail: Planned } = $props();

  const note = $derived.by((): { icon: IconName; lines: string[] } | null => {
    const { state } = mail;
    switch (state.kind) {
      case "waiting":
        return null;
      case "sending":
        return { icon: "send", lines: [t("schedule.sending")] };
      case "retrying":
        return { icon: "refresh", lines: [errorText(state), t("schedule.next_try", { when: whenInText(state.next, outbox.now) })] };
      case "paused":
        return { icon: "pen", lines: [t("schedule.paused")] };
      case "failed":
        return { icon: "alert", lines: [errorText(state), ...state.refused] };
    }
  });
</script>

{#if note}
  <div class="planned-note" data-failed={mail.state.kind === "failed"}>
    <Icon name={note.icon} />
    <div data-selectable>
      {#each note.lines as line, index (index)}<p dir="auto">{line}</p>{/each}
    </div>
  </div>
{/if}
