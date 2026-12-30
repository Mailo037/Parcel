<script lang="ts">
  import { splitAddress } from "$lib/text";

  /** A mail address that is always read from left to right. When it is too long, the line breaks behind the @ first. */
  let { address }: { address: string } = $props();
  const [user, server] = $derived(splitAddress(address));
</script>

<bdi class="addr" dir="ltr"><span>{user}</span><span>{server}</span></bdi>
