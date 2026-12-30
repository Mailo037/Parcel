<script lang="ts">
  import type { Stamp } from "$lib/api/types.gen";
  import { initials } from "$lib/text";

  let { name, tone }: { name: string; tone: Stamp } = $props();
</script>

<span class="ini paper" data-tone={tone} aria-hidden="true">{initials(name)}</span>
