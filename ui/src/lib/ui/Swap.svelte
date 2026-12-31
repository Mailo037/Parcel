<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  /** Two icons for one place. A change turns one into the other, it never jumps. */
  let { on, off, active }: { on: IconName; off: IconName; active: boolean } = $props();
</script>

<Icon name={active ? on : off} />
