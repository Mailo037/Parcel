<script lang="ts">
  import type { Component } from "svelte";
  import { host } from "$lib/api";
  import { t } from "$lib/i18n";
  import { sidebar } from "$lib/state/sidebar.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Mark from "$lib/ui/Mark.svelte";

  let { Middle }: { Middle: Component | undefined } = $props();
  const frame = host().window;
</script>

<!-- The title bar. Free space in it moves the window, a double click maximizes it (Tauri does both). -->
<header class="top" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <IconButton icon="side" label={sidebar.open ? t("nav.hide_sidebar") : t("nav.show_sidebar")} onclick={sidebar.toggle} />
    <Mark />
    <span class="word" data-tauri-drag-region>Parcel</span>
  </div>
  <div class="middle" data-tauri-drag-region>
    {#if Middle}<Middle />{/if}
  </div>
  {#if frame}
    <div class="win">
      <button class="wb" aria-label={t("window.minimize")} onclick={frame.minimize}><Icon name="min" /></button>
      <button class="wb" aria-label={t("window.maximize")} onclick={frame.toggleMaximize}><Icon name="max" /></button>
      <button class="wb close" aria-label={t("window.close")} onclick={frame.close}><Icon name="x" /></button>
    </div>
  {/if}
</header>
