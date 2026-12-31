<script lang="ts">
  import type { Logo } from "./logos";

  /** A provider's logo in the middle of a stamp, in the colour of `.lg`. */
  let { logo }: { logo: Logo } = $props();
</script>

<g class="lg" transform="translate(9 13) scale(0.9167)">
  {#if "d" in logo}
    <path d={logo.d} />
  {:else}
    <text x="12" y="12.5" style:font-size="{logo.size}px">{logo.text}</text>
  {/if}
</g>
