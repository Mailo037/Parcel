<script lang="ts">
  import { shownFolders } from "$features";
  import { number, t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import Grip from "$lib/ui/Grip.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  let { open, onclose }: { open: boolean; onclose: () => void } = $props();
  let el: HTMLElement;
  const shown = $derived(shownFolders(place.account));

  $effect(() => {
    if (open) return layers.push(() => onclose(), el);
  });
</script>

<button class="dim" data-open={open} tabindex="-1" aria-hidden="true" onclick={onclose}></button>
<div class="pfold" bind:this={el} role="dialog" aria-label={t("nav.choose_folder")} data-open={open} inert={!open}>
  {#each shown as folder (folder.id)}
    {const count = $derived(folder.count?.(place.account) ?? 0)}
    <button
      class="mi"
      aria-current={place.folder === folder.id ? "page" : undefined}
      data-on={place.folder === folder.id}
      onclick={() => {
        // The folders stand below each other here, so the list comes from above or below.
        place.go(folder.id, "y");
        onclose();
      }}
      {@attach holds(() => folder.menu?.(place.account) ?? [])}
    >
      <Icon name={folder.icon} /><span>{t(folder.name)}</span><span class="n">{count > 0 ? number(count) : ""}</span>
    </button>
  {/each}
  <Grip up {onclose} />
</div>
