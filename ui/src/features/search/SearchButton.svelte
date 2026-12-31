<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { menu } from "$lib/state/menu.svelte";
  import { arrives, leaves } from "$lib/ui/elastic";
  import Field from "$lib/ui/Field.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { FILTERS, search } from "./search.svelte";

  /** On the phone the search is a page of its own: the field takes the head, and the list below shows what it finds. */
  let input: HTMLInputElement | undefined = $state();
  const side = () => ({ x: 1 });
  /** The back button of the phone and Escape end it. */
  const layer: Attachment<HTMLElement> = (el) => layers.push(() => search.end(), el, true);

  /** Several filters can be on at once, so the menu stays open while they are turned on and off. */
  function filters(event: MouseEvent & { currentTarget: HTMLElement }) {
    input?.blur();
    menu.under(event.currentTarget, [
      FILTERS.map((filter) => ({
        text: t(filter.name),
        icon: filter.icon,
        checked: search[filter.id],
        act: () => search.toggle(filter.id),
      })),
    ]);
  }
</script>

<!-- The search bar below the mailboxes opens it. -->
{#if search.open}
  <div class="psearch" {@attach layer} in:arrives={{ way: side }} out:leaves={{ way: side }}>
    <IconButton look="ptile" icon="back" label={t("search.close")} onclick={() => search.end()} />
    <Field
      look="search"
      on="head"
      label={t("search.label")}
      placeholder={t("search.label")}
      value={search.text}
      bind:input
      data-autofocus
      oninput={(event) => search.type(event.currentTarget.value)}
      onkeydown={(event) => {
        if (event.key !== "Enter") return;
        search.keep();
        input?.blur();
      }}
      onclear={() => {
        search.run("");
        input?.focus();
      }}
    />
    <IconButton look="ptile" icon="filter" label={t("search.filters")} active={search.filtered} onclick={filters} />
  </div>
{/if}
