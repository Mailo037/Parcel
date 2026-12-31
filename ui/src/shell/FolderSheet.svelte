<script lang="ts">
  import { extras, folders } from "$features";
  import { number, t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { prefs, setPrefs } from "$lib/state/prefs.svelte";
  import Grip from "$lib/ui/Grip.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Segments from "$lib/ui/Segments.svelte";

  let { open, onclose }: { open: boolean; onclose: () => void } = $props();
  let el: HTMLElement;
  const shown = $derived(folders.filter((folder) => !folder.hidden?.(place.account) || place.folder === folder.id));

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
        place.go(folder.id);
        onclose();
      }}
      {@attach holds(() => folder.menu?.(place.account) ?? [])}
    >
      <Icon name={folder.icon} /><span>{t(folder.name)}</span><span class="n">{count > 0 ? number(count) : ""}</span>
    </button>
  {/each}
  {#each extras as extra (extra.id)}
    <button
      class="mi"
      onclick={() => {
        onclose();
        extra.act();
      }}
    >
      <Icon name={extra.icon} /><span>{t(extra.name)}</span>
    </button>
  {/each}
  <Segments
    label={t("view.name")}
    value={prefs.density}
    options={[
      { id: "spacious", name: t("view.spacious"), icon: "roomy" },
      { id: "compact", name: t("view.compact"), icon: "dense" },
    ]}
    onchange={(density) => setPrefs({ density })}
  />
  <Grip up {onclose} />
</div>
