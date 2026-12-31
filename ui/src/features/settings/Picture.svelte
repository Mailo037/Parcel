<script lang="ts">
  import type { Density } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";

  /** Parcel as a small drawing. It takes the colours of the theme it shows, whatever the app itself looks like. */
  let { theme, density }: { theme: "light" | "dark"; density: Density } = $props();

  const TONES = ["home", "studio", "private", "other", "club", "home", "studio"];
  const roomy = $derived(density === "spacious");
  /** Rows of the list: their height and how many fit. */
  const row = $derived(roomy ? 19 : 12);
  const rows = $derived(TONES.slice(0, roomy ? 4 : 7));
</script>

{#if screen.phone}
  <svg class="paint" data-theme={theme} viewBox="0 0 96 112" preserveAspectRatio="xMidYMin slice" aria-hidden="true">
    <rect class="head" width="96" height="112" />
    <rect class="onhead" x="9" y="10" width="30" height="5" rx="2.5" />
    {#each TONES.slice(0, 4) as tone, index (index)}
      <rect data-tone={tone} class="tone" x={9 + index * 15} y="21" width="11" height={roomy ? 9 : 7} rx="2.5" />
    {/each}
    <rect class="panel" y={roomy ? 37 : 33} width="96" height="100" rx="10" />
    {#each rows as tone, index (index)}
      {@render line(tone, 8, (roomy ? 43 : 38) + index * row, 80)}
    {/each}
    <rect class="bar" x={roomy ? 14 : 24} y={roomy ? 95 : 97} width={roomy ? 52 : 34} height={roomy ? 12 : 10} rx="6" />
    <rect class="accent" x={roomy ? 70 : 62} y={roomy ? 95 : 97} width={roomy ? 12 : 10} height={roomy ? 12 : 10} rx="3.5" />
  </svg>
{:else}
  <svg class="paint" data-theme={theme} viewBox="0 0 160 96" preserveAspectRatio="xMinYMin slice" aria-hidden="true">
    <rect class="ground" width="160" height="96" />
    <rect class="accent" x="7" y="8" width={roomy ? 30 : 9} height="9" rx="3" />
    {#each TONES.slice(0, 5) as _, index (index)}
      <rect class="text" x="9" y={25 + index * 9} width={roomy ? 26 - (index % 3) * 5 : 5} height="4" rx="2" />
    {/each}
    <rect class="panel" x={roomy ? 43 : 22} y="8" width="52" height="96" rx="5" />
    {#each rows as tone, index (index)}
      {@render line(tone, roomy ? 48 : 27, 13 + index * row, 42)}
    {/each}
    <rect class="panel" x={roomy ? 99 : 78} y="8" width={roomy ? 54 : 75} height="96" rx="5" />
    <rect class="paper" x={roomy ? 103 : 82} y="12" width={roomy ? 46 : 67} height="22" rx="3" />
    {#each [40, 34, 42, 28, 38] as width, index (index)}
      <rect class="text" x={roomy ? 105 : 84} y={43 + index * 9} {width} height="3" rx="1.5" />
    {/each}
  </svg>
{/if}

{#snippet line(tone: string, x: number, y: number, width: number)}
  <rect data-tone={tone} class="tone" {x} {y} width={roomy ? 9 : 7} height={roomy ? 11 : 8} rx="2" />
  <rect class="ink" x={x + 13} {y} width={width * 0.45} height="3" rx="1.5" />
  <rect class="text" x={x + 13} y={y + 5} width={width - 14} height="3" rx="1.5" />
  {#if roomy}<rect class="text" x={x + 13} y={y + 10} width={width - 22} height="3" rx="1.5" />{/if}
{/snippet}
