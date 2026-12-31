<script lang="ts">
  import { untrack } from "svelte";
  import type { MailRow } from "$lib/api";
  import { box } from "$features/inbox/box.svelte";
  import { archiveOrReturn } from "$features/inbox/menu";
  import { waits } from "$features/inbox/rows";
  import { whenInText } from "$features/schedule";
  import { t } from "$lib/i18n";
  import Icon from "$lib/ui/Icon.svelte";

  /** An open mail that waits says when it comes back. */
  let { mail }: { mail: MailRow } = $props();
  /** The line keeps its time while it folds away. */
  let at = $state(untrack(() => mail.snoozed));
  $effect.pre(() => {
    if (waits(mail)) at = mail.snoozed;
  });
</script>

<div class="unf" data-open={waits(mail)} inert={!waits(mail)}>
  <div>
    {#if at !== undefined}
      <p class="backline">
        <Icon name="clock" />
        <span>{t("snooze.comes_back", { when: whenInText(at, box.now) })}</span>
        <button class="lnk" onclick={() => archiveOrReturn(mail)}>{t("snooze.bring_back")}</button>
      </p>
    {/if}
  </div>
</div>
