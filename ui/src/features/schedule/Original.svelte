<script lang="ts">
  import PlainText from "$features/inbox/PlainText.svelte";
  import type { Draft } from "$lib/api";

  /** The mail that is answered or forwarded, as it goes along below the new one. */
  let { draft }: { draft: Draft | null } = $props();
</script>

{#if draft?.original && draft.original_intro}
  <div class="planned-original"><PlainText text={`${draft.original_intro}\n\n${draft.original.text}`} /></div>
{/if}
