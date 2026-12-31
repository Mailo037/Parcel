<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { layers } from "$lib/state/layers.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Grip from "./Grip.svelte";
  import { greet } from "./motion/live";

  interface Props {
    open: boolean;
    label: string;
    /** Extra class for the size of this sheet. */
    look?: string;
    role?: "dialog" | "alertdialog";
    /** Other sheets open from this one, so it stays below them in any case. */
    lowest?: boolean;
    onclose: () => void;
    children: Snippet;
  }
  let { open, label, look = "", role = "dialog", lowest = false, onclose, children }: Props = $props();
  let el: HTMLElement | undefined = $state();
  /** A sheet that opens from another one lies above it. */
  let depth = $state(0);

  // Escape, the back button of the phone and a click beside the sheet all close it.
  $effect(() => {
    if (!open) return;
    const below = untrack(() => layers.count);
    depth = lowest ? 0 : Math.min(below, 2);
    return layers.push(() => onclose(), el, lowest);
  });
  $effect(() => {
    if (open && el) greet(el);
  });

  /** The second half of a double click on whatever opened the sheet does not close it again. */
  const beside = (event: MouseEvent) => event.detail < 2 && onclose();
</script>

<button class="dim over" data-open={open} style:z-index={34 + depth * 2} tabindex="-1" aria-hidden="true" onclick={beside}></button>
<section
  bind:this={el}
  class={["sheet", look]}
  {role}
  aria-modal="true"
  aria-label={label}
  data-open={open}
  inert={!open}
  style:z-index={35 + depth * 2}
>
  <!-- On the phone it comes from below. A question stays in the middle, it wants an answer. -->
  {#if screen.phone && role === "dialog"}<Grip {onclose} />{/if}
  {@render children()}
</section>
