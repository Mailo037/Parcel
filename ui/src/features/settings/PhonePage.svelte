<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { settings } from "$lib/state/settings.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { greet } from "$lib/ui/motion/live";

  interface Props {
    open: boolean;
    /** Another page lies on top, so nobody can reach this one. */
    covered?: boolean;
    name: string;
    children: Snippet;
  }
  /** One page of the settings on the phone. It slides in over the one before. */
  let { open, covered = false, name, children }: Props = $props();
  let el: HTMLElement;
  /** It begins fresh each time: at the top, and without what somebody typed the last time. */
  let visit = $state(0);

  $effect.pre(() => {
    if (open) untrack(() => (visit += 1));
  });

  $effect(() => {
    if (!open) return;
    greet(el);
    return layers.push(() => settings.back(), el);
  });
</script>

<section class="pg pset" bind:this={el} aria-label={name} data-open={open} data-covered={covered} inert={!open || covered}>
  <header class="phd slim">
    <IconButton look="pib" icon="back" label={t("common.back")} onclick={() => settings.back()} />
    <h1>{name}</h1>
  </header>
  <main class="sheetbox">
    {#key visit}{@render children()}{/key}
  </main>
</section>
