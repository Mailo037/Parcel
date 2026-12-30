<script lang="ts">
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import { outbox } from "./outbox.svelte";
</script>

{#if outbox.failed}
  <div class="nofind"><Button icon="refresh" onclick={() => outbox.reload()}>{t("common.try_again")}</Button></div>
{:else if outbox.ready && outbox.entries.length === 0}
  <p class="empty">{t("empty.scheduled")}</p>
{/if}
