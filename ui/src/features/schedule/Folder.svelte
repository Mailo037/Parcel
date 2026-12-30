<script lang="ts">
  import { screen } from "$lib/state/screen.svelte";
  import DesktopList from "./DesktopList.svelte";
  import DesktopReader from "./DesktopReader.svelte";
  import PhoneRows from "./PhoneRows.svelte";
</script>

{#if screen.phone}<PhoneRows />{:else}<DesktopList /><DesktopReader />{/if}
