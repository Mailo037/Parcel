<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { glide } from "$lib/ui/scroll";
  import SnapSheet from "$lib/ui/SnapSheet.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { when, whenLabel } from "$features/schedule";
  import { desk } from "./desk.svelte";
  import { Fade } from "./fade.svelte";
  import Fields from "./Fields.svelte";
  import FilePicker from "./FilePicker.svelte";
  import type { Letter } from "./letter.svelte";
  import SendButton from "./SendButton.svelte";
  import Writing from "./Writing.svelte";

  let { letter }: { letter: Letter } = $props();

  /** With less room than this nobody sees enough of the own text. */
  const LEAST = 180;
  const sender = new Fade(() => letter.account);
  const time = new Fade(() => letter.at);
  const address = $derived(mailboxes.get(sender.shown)?.address);
  let gone = $state(0);

  /** With many mailboxes the chosen stamp may lie outside of the row. */
  const inSight: Attachment<HTMLElement> = (row) => {
    const chosen = row.querySelector('[data-on="true"]')?.getBoundingClientRect();
    const box = row.getBoundingClientRect();
    if (chosen) row.scrollLeft += (chosen.left + chosen.right - box.left - box.right) / 2;
  };

  /** With an open keyboard, or with a longer text, everything above the text goes away while somebody writes. */
  const makeRoom: Attachment<HTMLTextAreaElement> = (text) => {
    const box = text.closest<HTMLElement>(".snaps")!;
    const sheet = text.closest<HTMLElement>(".sheetbox")!;
    // The page goes to the beginning of the sheet, where it snaps anyway.
    const need = (height: number) => {
      const [{ top, bottom }, own] = [box.getBoundingClientRect(), text.getBoundingClientRect()];
      if (document.activeElement === text && own.top > top + 1 && bottom - own.top < height) glide(box, sheet.offsetTop);
    };
    const little = () => need(LEAST);
    const longer = () => need(text.offsetHeight);
    const size = new ResizeObserver(little);
    size.observe(box);
    text.addEventListener("focus", little);
    text.addEventListener("input", longer);
    return () => {
      size.disconnect();
      text.removeEventListener("focus", little);
      text.removeEventListener("input", longer);
    };
  };

  const pickTime = (event: MouseEvent & { currentTarget: HTMLElement }) =>
    when.ask(event.currentTarget, {
      mode: "send",
      at: letter.leavesAt,
      remind: letter.remind,
      answer: (at, remind) => {
        letter.at = at;
        letter.remind = remind;
      },
    });
</script>

<header class="phd slim">
  <IconButton
    look="pib"
    icon="x"
    label={t(letter.planned && letter.at !== null ? "compose.close_planned" : "compose.close")}
    onclick={() => desk.close()}
  />
  <div class="ctitle" data-from={gone > 1}>
    <h1>{t("compose.title")}</h1>
    <!-- The sender is always in sight. For a screen reader it still stands in its row. -->
    <span aria-hidden="true">{address}</span>
  </div>
  <FilePicker {letter} look="pib" />
</header>
<SnapSheet bind:gone>
  {#snippet above()}
    <!-- With one mailbox there is nothing to choose. -->
    {#if mailboxes.all.length > 1}
      <div class="strip from" role="group" aria-label={t("compose.send_from")} {@attach inSight}>
        {#each mailboxes.all as account (account.id)}
          <button
            data-on={account.id === letter.account}
            aria-pressed={account.id === letter.account}
            onclick={() => (letter.account = account.id)}
          >
            <span class="pst"><Stamp stamp={account.stamp} of={account} /></span><span>{account.name}</span>
          </button>
        {/each}
      </div>
    {/if}
    <div class="cflds">
      <div class="cfld">
        <span>{t("mail.from")}</span>
        <b data-out={sender.out}>{address}</b>
      </div>
      <Fields {letter} />
    </div>
  {/snippet}
  <div class="cbody"><Writing {letter} follow={makeRoom} /></div>
</SnapSheet>
<footer class="pfoot">
  <button class="goes" aria-haspopup="dialog" onclick={pickTime}>
    <Icon name="clock" />
    <span>
      <em>{t("compose.goes_out")}</em>
      <b data-out={time.out}>{time.shown === null ? t("compose.right_away") : whenLabel(time.shown, desk.now)}</b>
    </span>
    <Icon name="right" />
  </button>
  <SendButton {letter} />
</footer>
