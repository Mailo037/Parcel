<script lang="ts">
  import Link from "$lib/ui/Link.svelte";
  import { linked } from "./links";

  let { text }: { text: string } = $props();
</script>

{#each linked(text) as piece, index (index)}{#if piece.href}<Link href={piece.href} dir="ltr">
      {piece.text}
    </Link>{:else}{piece.text}{/if}{/each}
