<script lang="ts">
  import { untrack } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { DIRECTED, type IconName } from "./icons";
  import { Live, still } from "./motion/live";

  /** `on` only for icons that can be switched on, such as the star. A new name turns the icon into the other one. */
  let { name, on }: { name: IconName; on?: boolean } = $props();

  // Only the first drawing is written here. After that the two paths belong to `Live`, which moves them.
  const first = untrack(() => ({ name, on, ...still(name, on), flip: DIRECTED.has(name) }));

  const alive: Attachment<SVGSVGElement> = (svg) => {
    const live = new Live(svg, first.name, first.on);
    $effect(() => live.become(name, on));
    return () => live.end();
  };
</script>

<svg class="ic" viewBox="0 0 24 24" aria-hidden="true" data-icon={name} data-flip={first.flip ? "" : undefined} {@attach alive}>
  <path class="l" d={first.l} />
  <path class="f" d={first.f} />
</svg>
