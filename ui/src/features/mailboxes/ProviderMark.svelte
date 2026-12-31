<script lang="ts">
  import type { Provider } from "$lib/api";
  import { PAPER, STAMP_NAMES } from "$lib/ui/stamps";
  import { OTHER } from "./connect";

  /** A small stamp with letters. Logos belong to the providers, so Parcel shows none. */
  let { provider }: { provider: Provider } = $props();
  const letters = $derived(
    provider.id === OTHER.id ? "@" : /^[A-Z0-9]{2,3}$/.test(provider.name) ? provider.name : (Array.from(provider.name)[0] ?? "@"),
  );
  // Always the same paper for the same provider.
  const tone = $derived(STAMP_NAMES[Array.from(provider.id).reduce((sum, letter) => sum + letter.codePointAt(0)!, 0) % STAMP_NAMES.length]);
</script>

<svg class="stamp letters" viewBox="0 0 40 48" data-tone={tone} aria-hidden="true">
  <path class="sb" d={PAPER} />
  <text x="20" y="25" data-long={letters.length > 1}>{letters}</text>
</svg>
