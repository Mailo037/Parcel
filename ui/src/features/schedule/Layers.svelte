<script lang="ts">
  import { screen } from "$lib/state/screen.svelte";
  import PhonePage from "./PhonePage.svelte";
  import WhenSheet from "./WhenSheet.svelte";
  import WhenWindow from "./WhenWindow.svelte";
</script>

{#if screen.phone}<PhonePage /><WhenSheet />{:else}<WhenWindow />{/if}
