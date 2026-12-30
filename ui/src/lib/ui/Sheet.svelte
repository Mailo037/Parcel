<script lang="ts">
  import type { Snippet } from "svelte";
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

  // Escape, the back button of the phone and a click beside the sheet all close it.
  $effect(() => {
    if (open) return layers.push(() => onclose(), el);
  });
</script>

<button class="dim over" data-open={open} tabindex="-1" aria-hidden="true" onclick={onclose}></button>
<section bind:this={el} class={["sheet", look]} {role} aria-modal="true" aria-label={label} data-open={open} inert={!open}>
  {@render children()}
</section>
