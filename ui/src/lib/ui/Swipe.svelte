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

  /** Before this, a finger may still want to scroll. */
  const START = 10;
  /** So far a row has to come, as a part of its width, and never further than this. */
  const PART = 0.3;
  const FARTHEST = 128;
  /** A side without an action gives way a little and no more. */
  const DEAD = 24;
  /** The time a row needs to slide out. The same as --fast. */
  const OUT = 160;
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import { menu } from "$lib/state/menu.svelte";
  import Icon from "./Icon.svelte";

  interface Props {
    /** What happens when the row is pulled to the left, and to the right. The sides stay the same in every language. */
    left?: SwipeAction;
    right?: SwipeAction;
    children: Snippet;
  }
  /** A row that can be pulled aside with a finger. What appears behind it says what will happen, and gets its colour once it will. */
  let { left, right, children }: Props = $props();

  let el: HTMLElement;
  let x = $state(0);
  let moving = $state(false);
  let busy = $state(false);
  let far = $state(FARTHEST);
  let finger: number | undefined;
  let from = { x: 0, y: 0 };
  let pulled = false;
  /** Most rows are never pulled. They do without the part behind them. */
  let used = $state(false);

  /** Stays the last one while the row slides back, so that the word does not vanish before the row covers it. */
  let side = $state<"left" | "right">("right");
  const action = $derived(side === "left" ? left : right);
  const armed = $derived(busy || (moving && action !== undefined && Math.abs(x) >= far));

  function down(event: PointerEvent) {
    pulled = false;
    if (busy || !event.isPrimary || event.pointerType === "mouse" || (!left && !right)) return;
    finger = event.pointerId;
    from = { x: event.clientX, y: event.clientY };
    far = Math.min(FARTHEST, el.offsetWidth * PART);
  }

  function move(event: PointerEvent) {
    if (event.pointerId !== finger) return;
    const way = event.clientX - from.x;
    if (!moving) {
      const down = Math.abs(event.clientY - from.y);
      // A long press has opened the menu, or the finger wants to scroll. A quick one is far away with its first step.
      if (menu.open || (down > START && down >= Math.abs(way))) finger = undefined;
      if (finger === undefined || Math.abs(way) < START || Math.abs(way) <= down) return;
      moving = pulled = used = true;
    }
    const before = armed;
    if (way !== 0) side = way < 0 ? "left" : "right";
    x = action ? way - Math.sign(way) * START : Math.sign(way) * DEAD * (1 - DEAD / (DEAD + Math.abs(way)));
    if (armed && !before) navigator.vibrate?.(8);
  }

  async function up(event: PointerEvent) {
    if (event.pointerId !== finger) return;
    finger = undefined;
    const now = event.type === "pointerup" && armed ? action : undefined;
    moving = false;
    if (!now) {
      x = 0;
      return;
    }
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

  /** The finger that lets go of a row does not open it. A click without a pointer comes from a keyboard. */
  function click(event: MouseEvent) {
    if (!pulled || event.detail === 0) return;
    pulled = false;
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
<div
  class="swipe"
  bind:this={el}
  data-moving={moving}
  data-away={x !== 0}
  data-gone={busy}
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onclickcapture={click}
>
  {#if used && action}
    <div class="under" data-side={side} data-tone={action.tone} data-on={armed} aria-hidden="true">
      <Icon name={action.icon} /><span dir="auto">{action.text}</span>
    </div>
  {/if}
  <div class="slip" style:transform={x === 0 ? null : `translateX(${x}px)`}>{@render children()}</div>
</div>
