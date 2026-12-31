<script lang="ts">
  import Link from "$lib/ui/Link.svelte";
  import { direction } from "./direction";
  import { linked } from "./links";
  import { cut, LONG_TEXT } from "./quotes";

  /** One paragraph of plain text, with links. `depth` says how often it was quoted. */
  let { text, links, depth }: { text: string; links: boolean; depth?: number } = $props();
  const blocks = $derived((text.length > LONG_TEXT ? cut(text) : [text]).map((block) => (links ? linked(block) : [{ text: block }])));
</script>

<p dir={direction(blocks.flat()) ?? "ltr"} style:--depth={depth}>
  {#each blocks as pieces, index (index)}
    <span>
      {#each pieces as piece, index (index)}{#if piece.href}<Link href={piece.href} dir="ltr">
            {piece.text}
          </Link>{:else}{piece.text}{/if}{/each}
    </span>
  {/each}
</p>
