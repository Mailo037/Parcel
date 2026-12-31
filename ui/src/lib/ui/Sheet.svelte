<script lang="ts">
  import { untrack, type Snippet } from "svelte";
  import { layers } from "$lib/state/layers.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Grip from "./Grip.svelte";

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

  /** Tab stays inside the sheet, because everything behind it is out of reach. */
  function round(event: KeyboardEvent) {
    if (event.key !== "Tab" || !el) return;
    const all = [
      ...el.querySelectorAll<HTMLElement>("a[href], button:not(:disabled), input:not(:disabled), textarea, [tabindex='0']"),
    ].filter((item) => item.tabIndex >= 0 && item.offsetParent !== null && !item.closest("[inert]"));
    const at = all.indexOf(document.activeElement as HTMLElement);
    const leaves = event.shiftKey ? at <= 0 : at === all.length - 1;
    if (!leaves) return;
    event.preventDefault();
    all.at(event.shiftKey ? -1 : 0)?.focus();
  }
</script>

<button class="dim over" data-open={open} style:z-index={34 + depth * 2} tabindex="-1" aria-hidden="true" onclick={onclose}></button>
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
  bind:this={el}
  class={["sheet", look]}
  {role}
  aria-modal="true"
  aria-label={label}
  data-open={open}
  inert={!open}
  style:z-index={35 + depth * 2}
  onkeydown={round}
>
  <!-- On the phone it comes from below. A question stays in the middle, it wants an answer. -->
  {#if screen.phone && role === "dialog"}<Grip {onclose} />{/if}
  {@render children()}
</section>
