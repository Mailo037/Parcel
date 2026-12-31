<script lang="ts">
  import type { Snippet } from "svelte";

  /** What belongs together on a page of the settings, under its own small title. */
  let { name, children }: { name: string; children: Snippet } = $props();
  const id = $props.id();
</script>

<section class="setpart" aria-labelledby={id}>
  <h3 {id}>{name}</h3>
  {@render children()}
</section>
