<script lang="ts">
  let { text }: { text: string } = $props();
  const paragraphs = $derived(
    text
      .replace(/\r\n?/g, "\n")
      .split(/\n{2,}/)
      .filter((part) => part.trim()),
  );
</script>

<div class="plain" data-selectable>
  {#each paragraphs as paragraph, index (index)}<p dir="auto">{paragraph}</p>{/each}
</div>
