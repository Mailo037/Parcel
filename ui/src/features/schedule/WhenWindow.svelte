<script lang="ts">
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Calendar from "./Calendar.svelte";
  import { beside } from "./position";
  import RunningNote from "./RunningNote.svelte";
  import { whenInText, whenShort } from "./times";
  import { when } from "./when.svelte";

  const picker = $derived(when.picker);
  /** The window where a mail is written has a button of its own that really plans it, so here it only says "Choose". */
  const words = {
    send: ["when.send_title", "when.choose"],
    move: ["when.move_title", "when.schedule_for"],
    snooze: ["when.snooze_title", "when.snooze_until"],
  } as const;
  const mode = $derived(when.question?.mode ?? "send");
  const title = $derived(t(words[mode][0]));
  let el: HTMLElement;
  let spot = $state({ x: 0, y: 0 });

  function place() {
    const anchor = when.anchor?.isConnected ? when.anchor.getBoundingClientRect() : null;
    const size = { width: el.offsetWidth, height: el.offsetHeight };
    spot = beside(anchor, size, { width: window.innerWidth, height: window.innerHeight }, getComputedStyle(el).direction === "rtl");
  }

  $effect(() => {
    if (!when.open) return;
    place();
    return layers.push(() => when.close(), el);
  });
</script>

<svelte:window onresize={() => when.open && place()} />

<button class="catch" data-open={when.open} tabindex="-1" aria-hidden="true" onclick={() => when.close()}></button>
<div
  class="pop when"
  bind:this={el}
  role="dialog"
  aria-modal="true"
  aria-label={title}
  data-open={when.open}
  inert={!when.open}
  style:left="{spot.x}px"
  style:top="{spot.y}px"
>
  {#if picker}
    <div class="qk">
      <h2>{title}</h2>
      {#if mode === "send" && when.question?.at !== null}
        <button class="mi" onclick={() => when.choose(null)}><span>{t("when.right_away")}</span></button>
      {/if}
      {#each picker.quick as choice, index (choice.id)}
        <button class="mi" data-autofocus={index === 0 || undefined} onclick={() => when.choose(choice.at)}>
          <span>{t(`when.quick_${choice.id}`)}</span><time>{whenShort(choice.at)}</time>
        </button>
      {/each}
      {#if mode !== "snooze"}<RunningNote />{/if}
    </div>
    <Calendar {picker} size="sm" ondone={() => when.choose(picker.at)} />
    <Button kind="main" onclick={() => when.choose(picker.at)}>
      <span aria-live={picker.late ? "assertive" : "off"}>
        {picker.late ? t("when.over") : t(words[mode][1], { when: whenInText(picker.at) })}
      </span>
    </Button>
  {/if}
</div>
