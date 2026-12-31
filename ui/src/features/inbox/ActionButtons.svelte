<script lang="ts">
  import type { MailRow } from "$lib/api";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { actionsFor } from "./actions";

  interface Props {
    /** The open mail, or all that were chosen. */
    mails: readonly MailRow[];
    look?: string;
  }
  /** A button for everything that other features can do with mail. */
  let { mails, look }: Props = $props();
  const all = $derived(actionsFor(mails));
</script>

{#each all as { action, mails: some } (action.id)}
  <IconButton {look} icon={action.icon} label={action.name(some)} onclick={(event) => action.act(some, event.currentTarget)} />
{/each}
