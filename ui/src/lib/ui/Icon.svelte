<script lang="ts">
  import { DIRECTED, ICONS, type IconName } from "./icons";

  let { name }: { name: IconName } = $props();
  const icon = $derived(ICONS[name]);
</script>

<svg class="ic" viewBox="0 0 24 24" aria-hidden="true" data-flip={DIRECTED.has(name) || undefined}>
  {#if icon.l}<path class="l" d={icon.l} />{/if}
  {#if icon.f}<path class="f" d={icon.f} />{/if}
</svg>
