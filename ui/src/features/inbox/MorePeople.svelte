<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";

  /** A button that folds out the people who did not fit into the head of the mail. */
  let { count, children }: { count: number; children: Snippet } = $props();
  let open = $state(false);
</script>

{#if count > 0}
  <button type="button" class="lnk" aria-expanded={open} onclick={() => (open = !open)}>{t("mail.more_people", { n: count })}</button>
  <div class="unf" data-open={open} inert={!open}><div>{@render children()}</div></div>
{/if}
