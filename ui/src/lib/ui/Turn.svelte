<script lang="ts">
  import type { Snippet } from "svelte";
  import { arrives, leaves, type Way } from "./elastic";

  /** Words that are exchanged as a whole when `id` changes, such as a title. The old ones go to one side, the new ones come from the other. Without a way they are exchanged at once. */
  let { id, way, children }: { id: unknown; way: () => Way | null; children: Snippet } = $props();
</script>

<span class="turn">
  {#key id}<span in:arrives={{ way }} out:leaves={{ way, far: 24 }}>{@render children()}</span>{/key}
</span>
