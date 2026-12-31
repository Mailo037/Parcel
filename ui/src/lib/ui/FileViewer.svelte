<script lang="ts">
  import { fileSize, t } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import { viewer } from "$lib/state/viewer.svelte";
  import IconButton from "./IconButton.svelte";
  import Sheet from "./Sheet.svelte";
  import Spinner from "./Spinner.svelte";
  import { MAX, MIN } from "./zoom.svelte";

  const zoom = $derived(viewer.zoom);

  function keys(event: KeyboardEvent) {
    const typing = event.target instanceof Element && event.target.closest("input, textarea");
    if (!viewer.open || event.altKey || event.metaKey || typing) return;
    const act = { "+": () => zoom.in(), "=": () => zoom.in(), "-": () => zoom.out(), "0": () => zoom.to(1, undefined, true) }[event.key];
    if (!act) return;
    event.preventDefault();
    act();
  }
</script>

<svelte:window onkeydown={keys} />

<Sheet open={viewer.open} label={viewer.item?.name ?? ""} look="fview" onclose={() => viewer.close()}>
  <header>
    <h2><bdi>{viewer.item?.name}</bdi><span>{fileSize(viewer.item?.size ?? 0)}</span></h2>
    <!-- On the phone two fingers zoom, and the head has no room for more. -->
    {#if !screen.phone}
      <span class="fzoom" role="group" aria-label={t("files.zoom")}>
        <IconButton icon="min" label={t("files.zoom_out")} aria-keyshortcuts="-" disabled={zoom.scale <= MIN} onclick={() => zoom.out()} />
        <button class="fpct" aria-label={t("files.zoom_fit")} aria-keyshortcuts="0" onclick={() => zoom.to(1, undefined, true)}>
          {Math.round(zoom.scale * 100)}%
        </button>
        <IconButton icon="plus" label={t("files.zoom_in")} aria-keyshortcuts="+" disabled={zoom.scale >= MAX} onclick={() => zoom.in()} />
      </span>
    {/if}
    {#if viewer.item}
      {const item = viewer.item}
      <IconButton icon="download" label={t("common.save")} onclick={() => item.save()} />
    {/if}
    <IconButton icon="x" label={t("common.close")} onclick={() => viewer.close()} />
  </header>
  <div class="fsee" data-sight={viewer.item?.sight} data-zoomed={zoom.scale > 1} {@attach zoom.attach}>
    {#if viewer.broken}
      <p>{t("files.view_failed")}</p>
    {:else if viewer.url}
      <img
        src={viewer.url}
        alt={viewer.item?.name}
        draggable="false"
        data-glide={zoom.gliding}
        style:transform="translate({zoom.x}px, {zoom.y}px) scale({zoom.scale})"
        onerror={() => (viewer.broken = true)}
      />
    {:else if viewer.text !== null}
      <pre data-selectable dir="auto" style:font-size="calc(var(--t-sm) * {zoom.scale})">{viewer.text}</pre>
    {:else}
      <Spinner />
    {/if}
  </div>
</Sheet>
