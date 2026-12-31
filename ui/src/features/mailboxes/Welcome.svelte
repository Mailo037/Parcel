<script lang="ts">
  import { feel } from "$lib/feel";
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import { drags, FLICK } from "$lib/ui/drag";
  import { restAfter, SPRINGS, swing } from "$lib/ui/motion/spring";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { PICTURE_NAMES } from "$lib/ui/stamps";
  import { addMailbox } from ".";

  const COUNT = PICTURE_NAMES.length;
  const MIDDLE = (COUNT - 1) / 2;
  /** How far a flick carries the wheel on, in stamps per pixel per millisecond. */
  const THROW = 1.6;
  const SETTLE = SPRINGS.bouncy;
  const calm = typeof matchMedia === "function" ? matchMedia("(prefers-reduced-motion: reduce)") : undefined;

  /** How far the wheel has turned, in stamps. Whole numbers are the places where it rests. */
  let turn = $state(0);
  let fan: HTMLElement;
  let frame = 0;
  let held = 0;

  /** The width of one place on the arc, and which way the page reads. */
  const measure = () => {
    const first = fan.firstElementChild as HTMLElement | null;
    const step = first ? first.offsetWidth - 18 : 58;
    return { step, dir: getComputedStyle(fan).direction === "rtl" ? -1 : 1 };
  };

  /** Where a stamp stands on the arc: 0 in the middle, a little more than the edge before it comes round on the other side. */
  const place = (index: number) => {
    const at = index - MIDDLE + turn;
    return ((((at + COUNT / 2) % COUNT) + COUNT) % COUNT) - COUNT / 2;
  };

  /** A tick each time another stamp reaches the middle. */
  const passed = (from: number, to: number) => {
    if (Math.round(from) !== Math.round(to)) feel("tick");
  };

  const settle = (goal: number) => {
    cancelAnimationFrame(frame);
    if (calm?.matches) {
      turn = goal;
      return;
    }
    const [from, start] = [turn, performance.now()];
    const end = restAfter(SETTLE, goal - from);
    const step = (now: number) => {
      const time = now - start;
      const next = from + (goal - from) * swing(SETTLE, time);
      passed(turn, next);
      turn = time >= end ? goal : next;
      if (time < end) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  };

  let size = { step: 58, dir: 1 };
  const wheel = drags({
    axis: "x",
    may: () => {
      cancelAnimationFrame(frame);
      size = measure();
      held = turn;
      return true;
    },
    move: (way) => {
      const next = held + (way * size.dir) / size.step;
      passed(turn, next);
      turn = next;
    },
    end: (way, speed, lost) => {
      if (lost) return settle(Math.round(held));
      const flung = Math.abs(speed) >= FLICK ? speed * size.dir * THROW : 0;
      settle(Math.round(held + (way * size.dir) / size.step + flung));
    },
  });

  $effect(() => () => cancelAnimationFrame(frame));
</script>

<!-- The first thing a new person sees. It takes the place of the list until there is a mailbox. -->
<div class="welcome">
  <div class="fan" aria-hidden="true" bind:this={fan} {@attach wheel}>
    {#each PICTURE_NAMES as stamp, index (stamp)}
      {const at = $derived(place(index))}
      <span
        style:--at={at}
        style:--at2={at * at}
        style:--seen={Math.min(1, Math.max(0, (COUNT / 2 - Math.abs(at)) * 2))}
        style:z-index={10 - Math.round(Math.abs(at) * 2)}
      >
        <Stamp {stamp} />
      </span>
    {/each}
  </div>
  <h2>{t("mailboxes.none")}</h2>
  <p>{t("mailboxes.none_text")}</p>
  <Button kind="main" icon="plus" onclick={() => addMailbox()}>{t("mailboxes.add")}</Button>
</div>
