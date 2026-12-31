<script lang="ts">
  import { t } from "$lib/i18n";
  import { menu } from "$lib/state/menu.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import { pullsAway } from "$lib/ui/away";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Swap from "$lib/ui/Swap.svelte";
  import { openMail } from "$features/inbox/open";
  import CodeText from "./CodeText.svelte";
  import { codes, spelled } from "./codes.svelte";

  /** Comes up wherever the person is in Parcel, because a code is needed right when it arrives. */
  const mail = $derived(codes.arrived);
  const copied = $derived(mail !== null && codes.copied === mail.id);
  /** It would lie right where the finger is about to choose something in a menu. */
  const shown = $derived(codes.open && !menu.open);

  let card: HTMLElement;

  function read() {
    if (!mail) return;
    codes.close();
    void openMail(mail.id).catch((error: unknown) => notices.fail(error));
  }
</script>

<aside
  class="codecard"
  role="status"
  data-open={shown}
  data-above={notices.toastOpen}
  inert={!shown}
  bind:this={card}
  {@attach pullsAway({
    axis: "x",
    sides: [-1, 1],
    at: (way) => `translate(calc(-50% + ${way}), 0)`,
    fades: () => card,
    close: () => codes.close(),
  })}
>
  {#if mail?.code}
    <button class="codewho" onclick={read}>
      <span><bdi>{t("code.from", { name: mail.from.name || mail.from.address })}</bdi></span>
      <CodeText code={mail.code} />
    </button>
    <button
      class="codecopy"
      data-on={copied}
      aria-label={copied ? t("common.copied") : t("code.copy_this", { code: spelled(mail.code) })}
      onclick={() => codes.copy(mail)}
    >
      <Swap active={copied} on="check" off="copy" /><span>{copied ? t("common.copied") : t("common.copy")}</span>
    </button>
    <IconButton icon="x" label={t("common.close")} onclick={() => codes.close()} />
  {/if}
</aside>
