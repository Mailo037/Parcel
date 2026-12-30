<script lang="ts">
  import type { Stamp } from "$lib/api/types.gen";
  import { PAPER, STAMPS } from "./stamps";

  let { stamp }: { stamp: Stamp } = $props();
  const layers = $derived(STAMPS[stamp]);
</script>

<svg class="stamp" viewBox="0 0 40 48" data-tone={stamp} aria-hidden="true">
  <path class="sb" d={PAPER} />
  <path class="s1" d={layers[0]} />
  <path class="s2" d={layers[1]} />
  <path class="s3" d={layers[2]} />
</svg>
