<script lang="ts">
  import { tick } from "svelte";
  import { fileSize, t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import Field from "$lib/ui/Field.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Sheet from "$lib/ui/Sheet.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { namer, viewer } from "./peek.svelte";
  import { MAX, MIN } from "./zoom.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { cleanName, saveCopy } from "./uploads.svelte";

  let input: HTMLInputElement | undefined = $state();

  // The name is marked without its ending, so that typing keeps the kind of file.
  $effect(() => {
    if (!namer.open || !input || !namer.fresh) return;
    namer.fresh = false;
    const field = input;
    void tick().then(() => {
      const dot = field.value.lastIndexOf(".");
      field.setSelectionRange(0, dot > 0 ? dot : field.value.length);
    });
  });

  const zoom = $derived(viewer.zoom);

  function keys(event: KeyboardEvent) {
    if (!viewer.open || event.altKey || event.metaKey || (event.target as Element).closest("input, textarea")) return;
    const act = { "+": () => zoom.in(), "=": () => zoom.in(), "-": () => zoom.out(), "0": () => zoom.to(1, undefined, true) }[event.key];
    if (!act) return;
    event.preventDefault();
    act();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (cleanName(namer.name)) namer.save();
  }
</script>

<svelte:window onkeydown={keys} />

<Sheet open={viewer.open} label={viewer.file?.name ?? ""} look="fview" onclose={() => viewer.close()}>
  <header>
    <h2><bdi>{viewer.file?.name}</bdi><span>{fileSize(viewer.file?.size ?? 0)}</span></h2>
    <!-- On the phone two fingers zoom, and the head has no room for more. -->
    {#if !screen.phone}
      <span class="fzoom" role="group" aria-label={t("compose.zoom")}>
        <IconButton
          icon="min"
          label={t("compose.zoom_out")}
          aria-keyshortcuts="-"
          disabled={zoom.scale <= MIN}
          onclick={() => zoom.out()}
        />
        <button class="fpct" aria-label={t("compose.zoom_fit")} aria-keyshortcuts="0" onclick={() => zoom.to(1, undefined, true)}>
          {Math.round(zoom.scale * 100)}%
        </button>
        <IconButton icon="plus" label={t("compose.zoom_in")} aria-keyshortcuts="+" disabled={zoom.scale >= MAX} onclick={() => zoom.in()} />
      </span>
    {/if}
    {#if viewer.file}
      {const file = viewer.file}
      <IconButton icon="download" label={t("common.save")} onclick={() => saveCopy(file)} />
    {/if}
    <IconButton icon="x" label={t("common.close")} onclick={() => viewer.close()} />
  </header>
  <div class="fsee" data-sight={viewer.file?.sight} data-zoomed={zoom.scale > 1} {@attach zoom.attach}>
    {#if viewer.broken}
      <p>{t("compose.view_failed")}</p>
    {:else if viewer.url}
      <img
        src={viewer.url}
        alt={viewer.file?.name}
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

<Sheet open={namer.open} label={t("compose.rename_file")} look="ask fname" onclose={() => namer.close()}>
  <form novalidate onsubmit={submit}>
    <h2>{t("compose.rename_file")}</h2>
    <Field label={t("compose.file_name")} bind:value={namer.name} bind:input data-autofocus autocomplete="off" spellcheck="false" />
    <footer class="acts">
      <span class="gap"></span>
      <Button onclick={() => namer.close()}>{t("common.cancel")}</Button>
      <Button kind="main" type="submit" disabled={!cleanName(namer.name)}>{t("common.save")}</Button>
    </footer>
  </form>
</Sheet>
