<script lang="ts">
  import { feel } from "$lib/feel";
  import { atEdge, drags, give } from "./drag";
  import Icon from "./Icon.svelte";
  import { stir } from "./motion/live";
  import Spinner from "./Spinner.svelte";

  /**
   * Stands right before a list. The list is pulled down at its start, and `act` looks for something new. `far` tells
   * the list how many pixels lower it has to hang now.
   */
  let { busy, act, far = $bindable(0) }: { busy: boolean; act: () => unknown; far?: number } = $props();

  /** So far the list has to come, never further than `MOST`, and here it waits while something is on its way. */
  const FAR = 64;
  const MOST = 140;
  const REST = 52;

  let el: HTMLElement;
  let way = $state(0);
  let moving = $state(false);
  const down = $derived(moving ? give(way, MOST) : busy ? REST : 0);
  $effect(() => {
    far = down;
  });
  const armed = $derived(busy || down >= FAR);

  $effect(() => {
    const box = el.parentElement!;
    /** The sheet of a phone page scrolls together with what stands above it. */
    const page = box.closest(".snaps") ?? box;
    return drags({
      axis: "y",
      may: (way, first) => way > 0 && !busy && first.pointerType !== "mouse" && atEdge(first, page),
      move(to) {
        const before = armed;
        moving = true;
        way = Math.max(0, to);
        if (armed !== before) feel(armed ? "snap" : "release");
        if (armed && !before) stir(el);
      },
      end(to) {
        moving = false;
        way = 0;
        if (give(Math.max(0, to), MOST) >= FAR) void act();
      },
    })(box) as () => void;
  });
</script>

<div class="fresh" bind:this={el} data-moving={moving} data-on={armed} style:--far={down / FAR} aria-hidden="true">
  {#if busy}<Spinner />{:else}<Icon name="refresh" />{/if}
</div>
