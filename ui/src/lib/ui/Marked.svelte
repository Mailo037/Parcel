<script lang="ts">
  import { findWords } from "$lib/text";

  /** A text with the places marked where the words of a search are. */
  let { text, words }: { text: string; words: readonly string[] } = $props();
  const parts = $derived.by(() => {
    const places = words.length > 0 ? findWords(text, words) : [];
    const all: { text: string; hit: boolean }[] = [];
    let at = 0;
    for (const [start, end] of places) {
      if (start > at) all.push({ text: text.slice(at, start), hit: false });
      all.push({ text: text.slice(start, end), hit: true });
      at = end;
    }
    if (at < text.length) all.push({ text: text.slice(at), hit: false });
    return all;
  });
</script>

{#each parts as part, index (index)}{#if part.hit}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}
