<script lang="ts">
  import { dayMonth, time } from "$lib/i18n";

  /** Each one is a path of its own, so that they are drawn one after the other. */
  const WAVES = [
    "M83 24c8-6 14 6 22 0s14 6 22 0 14 6 21 0",
    "M85 37c8-6 14 6 22 0s14 6 22 0 14 6 19 0",
    "M85 50c8-6 14 6 22 0s14 6 22 0 14 6 19 0",
    "M83 63c8-6 14 6 22 0s14 6 22 0 14 6 21 0",
  ];
  /** The round postmark with the date and the time of a mail. */
  let { date }: { date: number } = $props();
  const day = $derived(dayMonth(date));
  const clock = $derived(time(date));
  /** Dates are longer in some languages. The letters shrink until the longer line fits into the circle. */
  const letters = $derived(Math.max(day.length, clock.length, 6));
</script>

<svg class="mk" viewBox="0 0 150 84" aria-hidden="true">
  <path pathLength="1" d="M42 5a37 37 0 1 1 0 74 37 37 0 0 1 0-74z" />
  {#each WAVES as d (d)}<path pathLength="1" {d} />{/each}
</svg>
<time class="date" style:--letters={letters} datetime={new Date(date).toISOString()}><b>{day}</b>{clock}</time>
