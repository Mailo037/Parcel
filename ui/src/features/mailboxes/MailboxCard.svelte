<script lang="ts">
  import type { Stamp as Name } from "$lib/api";
  import Stamp from "$lib/ui/Stamp.svelte";

  /** How a mailbox looks everywhere in Parcel. Follows the fields below it while somebody types. */
  let { name, address, stamp }: { name: string; address: string; stamp: Name } = $props();
</script>

<div class="card paper" data-tone={stamp}>
  <span class="pst"><Stamp {stamp} /></span>
  <span><b><bdi>{name}</bdi></b><em dir="ltr">{address}</em></span>
</div>
