<script lang="ts">
  import { tick } from "svelte";
  import { dayDistance, direction, number, t } from "$lib/i18n";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { dayAfterKey, dayTitle, monthTitle, monthWeeks, sameDay, weekdays } from "./calendar";
  import type { Picker } from "./picker.svelte";
  import { parseTime } from "./times";

  interface Props {
    picker: Picker;
    size: "sm" | "md";
    /** Enter in the time field. */
    ondone: () => void;
  }
  let { picker, size, ondone }: Props = $props();
  let grid: HTMLElement;
  /** The time after a press on one of the two buttons beside it. */
  let said = $state("");

  function shift(by: 1 | -1) {
    picker.shift(by);
    said = picker.text;
  }

  const weeks = $derived(monthWeeks(picker.month));
  const inMonth = (day: Date) => day.getMonth() === picker.month.getMonth();
  /** The one day that the Tab key reaches. The arrow keys go on from there. */
  const reached = $derived.by(() => {
    const days = weeks.flat();
    return days.find((day) => sameDay(day, picker.at)) ?? days.find((day) => inMonth(day) && dayDistance(day) >= 0)!;
  });

  async function pick(day: Date) {
    picker.pickDay(day);
    await tick();
    grid.querySelector<HTMLElement>('.day[tabindex="0"]')?.focus();
  }

  function keys(event: KeyboardEvent) {
    const day = dayAfterKey(reached, event.key, direction() === "rtl");
    if (!day) return;
    event.preventDefault();
    void pick(day);
  }

  function enter(event: KeyboardEvent) {
    if (event.key !== "Enter") return;
    event.preventDefault();
    const understood = parseTime(picker.text) !== null;
    picker.tidy();
    if (understood) ondone();
  }
</script>

<div class="cal">
  <div class="mon">
    <h2 aria-live="polite">{monthTitle(picker.month)}</h2>
    <IconButton icon="left" {size} label={t("when.previous_month")} aria-disabled={picker.firstMonth} onclick={() => picker.turn(-1)} />
    <IconButton icon="right" {size} label={t("when.next_month")} onclick={() => picker.turn(1)} />
  </div>
  <div class="grid" bind:this={grid} role="grid" tabindex="-1" aria-label={monthTitle(picker.month)} onkeydown={keys}>
    <div class="week" role="row">
      {#each weekdays() as name (name.long)}<span role="columnheader" aria-label={name.long}>{name.short}</span>{/each}
    </div>
    {#each weeks as week, index (index)}
      <div class="week" role="row">
        {#each week as day, at (at)}
          {const chosen = $derived(sameDay(day, picker.at))}
          <div role="gridcell" aria-selected={chosen}>
            <button
              type="button"
              class="day"
              aria-label={dayTitle(day)}
              aria-current={dayDistance(day) === 0 ? "date" : undefined}
              disabled={dayDistance(day) < 0}
              tabindex={day === reached ? 0 : -1}
              data-autofocus={day === reached || undefined}
              data-on={chosen}
              data-dim={!inMonth(day)}
              data-today={dayDistance(day) === 0}
              onclick={() => pick(day)}
            >
              {number(day.getDate())}
            </button>
          </div>
        {/each}
      </div>
    {/each}
  </div>
  <div class="clk">
    <IconButton icon="down" {size} label={t("when.earlier")} onclick={() => shift(-1)} />
    <input
      type="text"
      aria-label={t("when.time")}
      autocomplete="off"
      enterkeyhint="done"
      value={picker.text}
      oninput={(event) => picker.type(event.currentTarget.value)}
      onfocus={(event) => event.currentTarget.select()}
      onblur={() => picker.tidy()}
      onkeydown={enter}
    />
    <IconButton icon="up" {size} label={t("when.later")} onclick={() => shift(1)} />
    <span class="unseen" aria-live="polite">{said}</span>
  </div>
</div>
