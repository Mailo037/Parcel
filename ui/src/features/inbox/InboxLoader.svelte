<script lang="ts">
  import { untrack } from "svelte";
  import { folder } from "$features";
  import { place } from "$lib/state/place.svelte";
  import { box } from "./box.svelte";

  // The list follows the place: another folder, another mailbox, the unread filter or a lens load it anew.
  $effect(() => {
    void place.account;
    void box.unreadOnly;
    const own = !box.lens && folder(place.folder).List !== undefined;
    untrack(() => (own ? box.leave() : void box.load()));
  });
</script>
