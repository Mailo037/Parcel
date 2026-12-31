<script lang="ts">
  import { halves } from "./codes.svelte";

  let { code }: { code: string } = $props();
</script>

<!-- The space between the halves is only seen. Whoever marks and copies the text does not get it. -->
<b class="digits" dir="ltr">
  {#each halves(code) as half, index (index)}<span>{half}</span>{/each}
</b>
