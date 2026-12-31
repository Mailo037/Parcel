<script lang="ts">
  import { box } from "$features/inbox/box.svelte";
  import { t } from "$lib/i18n";
  import { place } from "$lib/state/place.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { FILTERS, search } from "./search.svelte";
  import Suggestions from "./Suggestions.svelte";

  /** Nothing found, but a filter or a mailbox may be the reason. */
  const narrowed = $derived(box.ready && box.rows.length === 0 && !box.next && !box.failed && (search.filtered || place.account !== null));
</script>

<!-- Above the results: what narrows them down. The phone has a button for it beside the field. Before anything is typed, what could be searched. -->
{#if search.words}
  {#if !screen.phone}<div class="sfilters" role="group" aria-label={t("search.filters")}>
      {#each FILTERS as filter (filter.id)}
        <Button kind="filter" active={search[filter.id]} onclick={() => search.toggle(filter.id)}>{t(filter.name)}</Button>
      {/each}
    </div>{/if}
  {#if narrowed}
    <div class="snone">
      <p>{t("search.none_here")}</p>
      <Button icon="search" onclick={() => search.everywhere()}>{t("search.everywhere")}</Button>
    </div>
  {/if}
{:else}
  <Suggestions />
{/if}
