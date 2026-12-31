<script lang="ts">
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { unfolds } from "$lib/ui/elastic";
  import { search } from "./search.svelte";
</script>

<!-- Below the mailboxes on the phone's head. Swiping down brings it back, a tap opens the search in the head. -->
{#if mailboxes.all.length > 0 && !search.open}
  <div class="sbar" transition:unfolds={{ on: true }}>
    <Button kind="blank" icon="search" onclick={() => search.start()}>{t("search.label")}</Button>
  </div>
{/if}
