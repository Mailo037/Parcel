<script lang="ts">
  import { atEdge, drags, give } from "./drag";
  import Icon from "./Icon.svelte";
  import Spinner from "./Spinner.svelte";

  /** Stands right before a list with the class `scroll`. The list is pulled down at its start, and `act` looks for something new. */
  let { busy, act }: { busy: boolean; act: () => unknown } = $props();

  /** So far the list has to come, never further than `MOST`, and here it waits while something is on its way. */
  const FAR = 64;
  const MOST = 140;
  const REST = 52;

  let el: HTMLElement;
  let way = $state(0);
  let moving = $state(false);
  const far = $derived(moving ? give(way, MOST) : busy ? REST : 0);
  const armed = $derived(busy || far >= FAR);

  $effect(() => {
    const box = el.parentElement!;
    return drags({
      axis: "y",
      may: (way, first) => way > 0 && !busy && first.pointerType !== "mouse" && atEdge(first, box),
      move(to) {
        const before = armed;
        moving = true;
        way = Math.max(0, to);
        if (armed && !before) navigator.vibrate?.(8);
      },
      end(to) {
        moving = false;
        way = 0;
        if (give(Math.max(0, to), MOST) >= FAR) void act();
      },
    })(box) as () => void;
  });
  $effect(() => {
    // The list of another place can still be on its way out.
    const { style } = el.parentElement!.querySelector<HTMLElement>(":scope > .scroll:not([inert])")!;
    if (far > 0) style.setProperty("transform", `translateY(${far}px)`);
    else style.removeProperty("transform");
  });
</script>

<div class="fresh" bind:this={el} data-moving={moving} data-on={armed} style:--far={far / FAR} aria-hidden="true">
  {#if busy}<Spinner />{:else}<Icon name="refresh" />{/if}
</div>
