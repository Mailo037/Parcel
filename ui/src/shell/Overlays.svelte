<script lang="ts">
  import { flushSync } from "svelte";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { menu } from "$lib/state/menu.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { tip } from "$lib/state/tip.svelte";
  import { pullsAway } from "$lib/ui/away";
  import Button from "$lib/ui/Button.svelte";
  import FileViewer from "$lib/ui/FileViewer.svelte";
  import Grip from "$lib/ui/Grip.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Sheet from "$lib/ui/Sheet.svelte";

  let el: HTMLElement;
  const GAP = 8;
  let left = $state(0);
  let top = $state(0);

  // The menu stays inside the window. On the phone it is a sheet and the place does not matter.
  $effect(() => {
    if (!menu.open) return;
    aimed = false;
    // The padding of .app is the room for the bars of a phone.
    const bars = getComputedStyle(el.parentElement!);
    const gap = (side: "Top" | "Right" | "Bottom" | "Left") => GAP + (parseFloat(bars[`padding${side}`]) || 0);
    left = Math.max(gap("Left"), Math.min(menu.ends ? menu.x - el.offsetWidth : menu.x, window.innerWidth - el.offsetWidth - gap("Right")));
    top = Math.max(gap("Top"), Math.min(menu.y, window.innerHeight - el.offsetHeight - gap("Bottom")));
    return layers.push(() => menu.close(), el);
  });

  /** A long press opens the menu while the finger is still down. Letting go then is not a click on what came up below it. */
  let aimed = false;
  const aim = () => (aimed = true);
  function beside() {
    if (aimed) menu.close();
  }

  function arrows(event: KeyboardEvent) {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const items = [...el.querySelectorAll<HTMLElement>(".mi")];
    const at = items.indexOf(document.activeElement as HTMLElement);
    items[(at + step + items.length) % items.length]?.focus();
  }
</script>

<button class="catch" data-open={menu.open} tabindex="-1" aria-hidden="true" onpointerdown={aim} onclick={beside} oncontextmenu={beside}
></button>
<div
  class="pop menu"
  bind:this={el}
  role="menu"
  aria-label={menu.head?.join("")}
  tabindex="-1"
  data-open={menu.open}
  inert={!menu.open}
  style:left="{left}px"
  style:top="{top}px"
  style:transform-origin="{menu.x - left}px {menu.y - top}px"
  onpointerdown={aim}
  onkeydown={arrows}
>
  {#if screen.phone}<Grip onclose={() => menu.close()} />{/if}
  {#if menu.head}
    <p class="about">
      <b dir="auto">{menu.head[0]}</b>{#if menu.head[1]}<span dir="ltr">{menu.head[1]}</span>{/if}
    </p>
  {/if}
  <!-- Every menu gets its own icons. Otherwise those of the last one would turn into them while it opens. -->
  {#key menu.opened}
    {#each menu.groups as group, index (index)}
      {#if index > 0}<hr class="line" />{/if}
      {#each group as item, line (line)}
        <button
          class="mi"
          role={item.checked !== undefined ? "menuitemcheckbox" : item.chosen === undefined ? "menuitem" : "menuitemradio"}
          aria-checked={item.checked ?? item.chosen}
          data-danger={item.danger}
          onclick={(event) => {
            if (!aimed && event.detail > 0) return;
            if (item.checked !== undefined) return menu.turn(item);
            // First the menu is gone, with its layer. What opens now lies above the right things and gets the focus back later.
            flushSync(() => menu.close());
            item.act();
          }}
        >
          <Icon name={item.icon} /><span>{item.text}</span>{#if item.checked !== undefined}<span class="mck" data-show={item.checked}>
              <Icon name="check" />
            </span>{:else if item.chosen}<Icon name="check" />{/if}
        </button>
      {/each}
    {/each}
  {/key}
</div>

<FileViewer />

<Sheet
  open={notices.questionOpen}
  label={notices.question?.title ?? ""}
  look="ask"
  role="alertdialog"
  onclose={() => notices.answer(false)}
>
  <h2>{notices.question?.title}</h2>
  <p>{notices.question?.text}</p>
  <footer class="acts">
    <span class="gap"></span>
    <Button data-autofocus onclick={() => notices.answer(false)}>{t("common.keep")}</Button>
    <Button kind="danger" onclick={() => notices.answer(true)}>{notices.question?.yes}</Button>
  </footer>
</Sheet>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (only keeps the message, there is nothing to press) -->
<div
  class="toast"
  role="status"
  data-open={notices.toastOpen}
  onpointerenter={() => notices.hold()}
  onpointerleave={() => notices.go()}
  onfocusin={() => notices.hold()}
  onfocusout={() => notices.go()}
  {@attach pullsAway({
    axis: "x",
    sides: [-1, 1],
    held: (on) => (on ? notices.hold() : notices.go()),
    close: () => notices.close(),
  })}
>
  <span>{notices.toast.text}</span>
  <button
    data-show={notices.toast.undo !== null}
    tabindex={notices.toastOpen ? 0 : -1}
    aria-keyshortcuts={notices.toast.action ? undefined : "Control+Z"}
    onclick={() => notices.undo()}
  >
    {notices.toast.action ?? t("common.undo")}
  </button>
</div>
{#if !screen.phone}<div class="tip" aria-hidden="true" data-open={tip.open} style:left="{tip.x}px" style:top="{tip.y}px">
    {tip.text}
  </div>{/if}
