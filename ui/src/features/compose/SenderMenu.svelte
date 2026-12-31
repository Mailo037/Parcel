<script lang="ts">
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { desk } from "./desk.svelte";

  const GAP = 8;
  let el: HTMLElement;
  let left = $state(0);
  let top = $state(0);
  const open = $derived(desk.picking !== null);
  const close = () => (desk.picking = null);

  // Under the button that asked, lined up with its start, and never outside of the window.
  $effect(() => {
    if (!desk.picking) return;
    const button = desk.picking.getBoundingClientRect();
    const rtl = getComputedStyle(desk.picking).direction === "rtl";
    const x = rtl ? button.right - el.offsetWidth : button.left;
    left = Math.max(GAP, Math.min(x, window.innerWidth - el.offsetWidth - GAP));
    top = Math.max(GAP, Math.min(button.bottom + 6, window.innerHeight - el.offsetHeight - GAP));
    const leave = layers.push(close, el);
    return () => {
      leave();
      close();
    };
  });

  function arrows(event: KeyboardEvent) {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const items = [...el.querySelectorAll<HTMLElement>(".mi")];
    const at = items.indexOf(document.activeElement as HTMLElement);
    items[(at + step + items.length) % items.length]?.focus();
  }
</script>

<button class="catch" data-open={open} tabindex="-1" aria-hidden="true" onclick={close} oncontextmenu={close}></button>
<div
  class="pop senders"
  bind:this={el}
  role="menu"
  tabindex="-1"
  aria-label={t("compose.send_from")}
  data-open={open}
  inert={!open}
  style:left="{left}px"
  style:top="{top}px"
  onkeydown={arrows}
>
  {#each mailboxes.all as account (account.id)}
    {const chosen = $derived(account.id === desk.letter?.account)}
    <button
      class="mi"
      role="menuitemradio"
      aria-checked={chosen}
      data-on={chosen}
      data-autofocus={chosen || undefined}
      onclick={() => {
        close();
        if (desk.letter) desk.letter.account = account.id;
      }}
    >
      <span class="st"><Stamp stamp={account.stamp} of={account} /></span>
      <span><b><bdi>{account.name}</bdi></b>{account.address}</span>
      <span class="tick" data-show={chosen}><Icon name="check" /></span>
    </button>
  {/each}
</div>
