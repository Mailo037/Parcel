<script lang="ts">
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { settings } from "$lib/state/settings.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";

  /** One page of the settings on the phone. It slides in over the one before. */
  let { open, name, children }: { open: boolean; name: string; children: Snippet } = $props();
  let el: HTMLElement;

  $effect(() => {
    if (open) return layers.push(() => settings.back(), el);
  });
</script>

<section class="pg pset" bind:this={el} aria-label={name} data-open={open} inert={!open}>
  <header class="phd slim">
    <IconButton look="pib" icon="back" label={t("common.back")} onclick={() => settings.back()} />
    <h1>{name}</h1>
  </header>
  <main class="sheetbox">{@render children()}</main>
</section>
