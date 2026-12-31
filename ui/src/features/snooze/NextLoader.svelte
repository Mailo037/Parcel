<script lang="ts">
  import { untrack } from "svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { next } from "./next.svelte";

  // Mail is counted anew after every change. Then the next one can be another one, or have another time.
  $effect(() => {
    const some = mailboxes.all.map(({ id }) => id).filter((id) => mailboxes.total("snoozed", id) > 0);
    untrack(() => void next.look(some));
  });
</script>
