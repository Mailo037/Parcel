<script lang="ts">
  import { features, folder } from "$features";
  import MailList from "$features/inbox/MailList.svelte";
  import Reader from "$features/inbox/Reader.svelte";
  import { place } from "$lib/state/place.svelte";
  import Sidebar from "./Sidebar.svelte";
  import TopBar from "./TopBar.svelte";

  const own = $derived(folder(place.folder).List);
  const top = features.find((feature) => feature.TopBar)?.TopBar;
</script>

<TopBar Middle={top} />
<div class="body">
  <Sidebar />
  {#if own}{const List = $derived(own)}<List />{:else}<MailList /><Reader />{/if}
</div>
