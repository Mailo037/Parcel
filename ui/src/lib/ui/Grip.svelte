<script lang="ts">
  import { pullsAway } from "./away";
  import { atEdge } from "./drag";

  /** `up` for what comes from the top and goes back there. */
  let { up = false, onclose }: { up?: boolean; onclose: () => void } = $props();
  /** The bar at the edge of a sheet that can be pulled away. A finger may take hold anywhere on the sheet, a mouse only here. */
  let bar: HTMLElement;

  $effect(() => {
    const sheet = bar.parentElement!;
    return pullsAway({
      axis: "y",
      sides: [up ? -1 : 1],
      at: (way) => `translateY(${way})`,
      // The dark ground lies right before its sheet.
      fades: () => sheet.previousElementSibling as HTMLElement,
      may: (first) => (first.pointerType !== "mouse" || bar.contains(first.target as Node)) && atEdge(first, sheet, up),
      close: () => onclose(),
    })(sheet) as () => void;
  });
</script>

<div class="grip" data-up={up} aria-hidden="true" bind:this={bar}></div>
