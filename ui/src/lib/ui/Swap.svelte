<script lang="ts">
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  /** Two icons for one place. A change blurs one out and the other in, it never jumps. */
  let { on, off, active }: { on: IconName; off: IconName; active: boolean } = $props();
</script>

<span class="swap" data-on={active}><Icon name={off} /><Icon name={on} /></span>
