<script lang="ts">
  import MailBody from "$features/inbox/MailBody.svelte";
  import PlainText from "$features/inbox/PlainText.svelte";
  import type { Draft, Mail } from "$lib/api";

  /** The words of a planned mail, or of the copy of a sent one. */
  let { draft, sent }: { draft: Draft | null; sent: Mail | null } = $props();
</script>

{#if draft}<PlainText text={draft.text} />{:else if sent}<MailBody mail={sent} />{/if}
