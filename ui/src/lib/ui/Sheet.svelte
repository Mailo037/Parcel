<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { layers } from "$lib/state/layers.svelte";

  interface Props {
    open: boolean;
    label: string;
    /** Extra class for the size of this sheet. */
    look?: string;
    role?: "dialog" | "alertdialog";
    onclose: () => void;
    children: Snippet;
  }
  let { open, label, look = "", role = "dialog", onclose, children }: Props = $props();
  let el: HTMLElement | undefined = $state();
  /** A sheet that opens from another one lies above it. */
  let depth = $state(0);

  // Escape, the back button of the phone and a click beside the sheet all close it.
  $effect(() => {
    if (!open) return;
    depth = Math.min(
      untrack(() => layers.count),
      2,
    );
    return layers.push(() => onclose(), el);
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
  {@render children()}
</section>
