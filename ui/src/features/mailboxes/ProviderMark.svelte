<script lang="ts">
  import type { Provider } from "$lib/api";
  import { PAPER, PICTURE_NAMES } from "$lib/ui/stamps";
  import { OTHER } from "./connect";
  import LogoMark from "$lib/ui/LogoMark.svelte";
  import { LOGOS } from "$lib/ui/logos";

  /** A small stamp: the provider's logo in white on the brand's colour, or letters for any other mailbox. */
  let { provider }: { provider: Provider } = $props();
  const logo = $derived(LOGOS[provider.id]);
  const letters = $derived(
    provider.id === OTHER.id ? "@" : /^[A-Z0-9]{2,3}$/.test(provider.name) ? provider.name : (Array.from(provider.name)[0] ?? "@"),
  );
  // Always the same paper for the same provider.
  const tone = $derived(
    PICTURE_NAMES[Array.from(provider.id).reduce((sum, letter) => sum + letter.codePointAt(0)!, 0) % PICTURE_NAMES.length],
  );
</script>

{#if logo}
  <svg class="stamp logo brand" viewBox="0 0 40 48" data-dark={logo.dark ?? false} style:--brand={logo.color} aria-hidden="true">
    <path class="sb" d={PAPER} />
    <LogoMark {logo} />
  </svg>
{:else}
  <svg class="stamp letters" viewBox="0 0 40 48" data-tone={tone} aria-hidden="true">
    <path class="sb" d={PAPER} />
    <text x="20" y="25" data-long={letters.length > 1}>{letters}</text>
  </svg>
{/if}
