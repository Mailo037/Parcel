<script lang="ts">
  import { t, time } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Grip from "$lib/ui/Grip.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Toggle from "$lib/ui/Toggle.svelte";
  import Calendar from "./Calendar.svelte";
  import RunningNote from "./RunningNote.svelte";
  import { whenInText, whenLabel, whenShort } from "./times";
  import { when } from "./when.svelte";

  const picker = $derived(when.picker);
  const own = $derived(picker?.own ?? false);
  const mode = $derived(when.question?.mode ?? "send");
  const snoozing = $derived(mode === "snooze");
  const title = $derived(own ? t("when.pick") : snoozing ? t("when.snooze_title") : t("when.ask"));
  const quick = $derived(picker && !picker.now ? picker.quick.find((choice) => choice.at === picker.at) : undefined);
  const other = $derived(picker !== null && !picker.now && !quick);
  /** Two tiles stand in a row. The last one is as wide as both when it would be alone there. */
  const alone = $derived(((picker?.quick.length ?? 0) + (snoozing ? 1 : 2)) % 2 === 1);
  /** What the main button does, or why it does not. */
  const action = $derived.by(() => {
    if (!picker) return "";
    if (picker.late) return t("when.over");
    if (mode === "send") return t("common.done");
    if (snoozing) return t("when.snooze_until", { when: whenInText(picker.at) });
    return picker.now ? t("when.send_now") : t("when.move_to", { when: whenInText(picker.at) });
  });
  let el: HTMLElement;
  let calendar: HTMLElement | undefined = $state();

  $effect(() => {
    if (when.open) return layers.push(() => when.close(), el);
  });
  // Escape and the back button of the phone first lead from the calendar to the suggestions.
  $effect(() => {
    if (when.open && picker && own) return layers.push(() => (picker.own = false), calendar);
  });

  const finish = () => picker && when.choose(picker.now ? null : picker.at);
</script>

<button class="catch" data-open={when.open} tabindex="-1" aria-hidden="true" onclick={() => when.close()}></button>
<div
  class="pop pplan"
  bind:this={el}
  role="dialog"
  aria-modal="true"
  aria-label={title}
  data-open={when.open}
  data-own={own}
  inert={!when.open}
>
  <Grip onclose={() => when.close()} />
  {#if picker}
    {#key picker}
      <header>
        <IconButton icon="back" label={t("when.back")} data-show={own} onclick={() => (picker.own = false)} />
        <h2>{title}</h2>
      </header>
      <div class="flap tilesf">
        <div>
          <div class="quicks">
            {#if !snoozing}
              <button data-on={picker.now} aria-pressed={picker.now} data-autofocus onclick={() => picker.pickNow()}>
                <b>{mode === "move" ? t("when.send_now") : t("when.right_away")}</b><span>{time(Date.now())}</span>
              </button>
            {/if}
            {#each picker.quick as choice, index (choice.id)}
              <button
                data-on={choice === quick}
                aria-pressed={choice === quick}
                data-autofocus={(snoozing && index === 0) || undefined}
                onclick={() => picker.pick(choice.at)}
              >
                <b>{t(`when.quick_${choice.id}`)}</b><span>{whenShort(choice.at)}</span>
              </button>
            {/each}
            <button data-on={other} aria-pressed={other} data-span={alone} onclick={() => picker.pickOther()}>
              <b>{t("when.another")}</b><span>{other ? whenLabel(picker.at) : t("when.pick_day")}</span>
            </button>
          </div>
        </div>
      </div>
      <div class="flap calf" bind:this={calendar}>
        <div><Calendar {picker} size="md" ondone={finish} /></div>
      </div>
      {#if when.question?.remind !== undefined}
        <Toggle on={picker.remind} label={t("when.remind")} onchange={(on) => (picker.remind = on)} />
      {/if}
      {#if !snoozing}<RunningNote />{/if}
      <Button kind="main" onclick={finish}><span aria-live={picker.late ? "assertive" : "off"}>{action}</span></Button>
    {/key}
  {/if}
</div>
