<script lang="ts">
  import { untrack } from "svelte";
  import { folder } from "$features";
  import { place } from "$lib/state/place.svelte";
  import { box } from "./box.svelte";

  // The list follows the place: another folder, another mailbox or the unread filter load it anew.
  $effect(() => {
    void place.account;
    void box.unreadOnly;
    if (!folder(place.folder).List) untrack(() => void box.load());
  });
</script>
