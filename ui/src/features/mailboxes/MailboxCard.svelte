<script lang="ts">
  import type { Color, Stamp as Name } from "$lib/api";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { tone } from "$lib/ui/stamps";
  import { swapIn, swapOut } from "$lib/ui/swap";

  /** How a mailbox looks everywhere in Parcel. Follows the fields below it while somebody types. */
  let { name, address, stamp, color, provider }: { name: string; address: string; stamp: Name; color: Color; provider: string } = $props();
</script>

<div class="card paper" data-tone={tone({ stamp, color })}>
  <!-- A new stamp comes in with its own colours while the old one goes, so no picture shows in the colours of the other. -->
  <span class="pst swap">
    {#key [stamp, color].join()}<span in:swapIn out:swapOut><Stamp {stamp} of={{ name, provider, color }} /></span>{/key}
  </span>
  <span><b><bdi>{name}</bdi></b><em dir="ltr">{address}</em></span>
</div>
