<script lang="ts" module>
  import type { IconName } from "./icons";

  export interface SwipeAction {
    text: string;
    icon: IconName;
    /** `danger` only for what deletes. `calm` for what is changed back as easily. */
    tone: "accent" | "danger" | "calm";
    /** The row is gone afterwards. It slides out instead of coming back. */
    leaves?: boolean;
    act: () => unknown;
  }

  /** So far a row has to come, as a part of its width, and never further than this. */
  const PART = 0.3;
  const FARTHEST = 128;
  /** A side without an action gives way a little and no more. */
  const DEAD = 24;
  /** The time a row needs to slide out. The same as --fast. */
  const OUT = 160;
</script>

<script lang="ts">
  import { type Snippet, tick } from "svelte";
  import { feel } from "$lib/feel";
  import { drags, give } from "./drag";
  import { unfolds } from "./elastic";
  import Icon from "./Icon.svelte";
  import { stir } from "./motion/live";

  interface Props {
    /** What happens when the row is pulled to the left, and to the right. The sides stay the same in every language. */
    left?: SwipeAction;
    right?: SwipeAction;
    /** It is new in the list, or on its way out of it. */
    arrives?: boolean;
    leaves?: boolean;
    children: Snippet;
  }
  /** A row that can be pulled aside with a finger or the mouse. What appears behind it says what will happen, and gets its colour once it will. */
  let { left, right, arrives = false, leaves = false, children }: Props = $props();

  let el: HTMLElement;
  let x = $state(0);
  let moving = $state(false);
  let busy = $state(false);
  let far = $state(FARTHEST);
  /** Most rows are never pulled. They do without the part behind them. */
  let used = $state(false);

  /** Stays the last one while the row slides back, so that the word does not vanish before the row covers it. */
  let side = $state<"left" | "right">("right");
  const action = $derived(side === "left" ? left : right);
  const armed = $derived(busy || (moving && action !== undefined && Math.abs(x) >= far));

  const drag = drags({
    axis: "x",
    may: () => !busy && (left !== undefined || right !== undefined),
    move(way) {
      const before = armed;
      if (!moving) far = Math.min(FARTHEST, el.offsetWidth * PART);
      moving = used = true;
      if (way !== 0) side = way < 0 ? "left" : "right";
      x = action ? way : give(way, DEAD);
      if (armed !== before) feel(armed ? "snap" : "release");
      // The part behind the row may come with this very step.
      if (armed && !before) void tick().then(() => stir(el.querySelector(".under")));
    },
    end(_way, _speed, lost) {
      const now = armed && !lost ? action : undefined;
      moving = false;
      if (now) void go(now);
      else x = 0;
    },
  });

  async function go(now: SwipeAction) {
    if (!now.leaves) {
      x = 0;
      now.act();
      return;
    }
    busy = true;
    x = side === "left" ? -el.offsetWidth : el.offsetWidth;
    await new Promise((done) => setTimeout(done, OUT));
    try {
      await now.act();
    } finally {
      // It is still there when the engine refused.
      busy = false;
      x = 0;
    }
  }
</script>

<div
  class="swipe"
  bind:this={el}
  data-moving={moving}
  data-away={x !== 0}
  data-gone={busy}
  data-leaving={leaves}
  in:unfolds|global={{ on: arrives }}
  {@attach drag}
>
  {#if used && action}
    <div class="under" data-side={side} data-tone={action.tone} data-on={armed} aria-hidden="true">
      <Icon name={action.icon} /><span dir="auto">{action.text}</span>
    </div>
  {/if}
  <div class="slip" style:transform={x === 0 ? null : `translateX(${x}px)`}>{@render children()}</div>
</div>
