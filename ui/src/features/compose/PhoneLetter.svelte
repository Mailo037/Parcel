<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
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
  const sender = new Fade(() => letter.account);
  const time = new Fade(() => letter.at);

  /** With many mailboxes the chosen stamp may lie outside of the row. */
  const inSight: Attachment<HTMLElement> = (row) => {
    const chosen = row.querySelector('[data-on="true"]')?.getBoundingClientRect();
    const box = row.getBoundingClientRect();
    if (chosen) row.scrollLeft += (chosen.left + chosen.right - box.left - box.right) / 2;
  };

  /** An open keyboard leaves room for little more than the text, so the text moves to the top. */
  const makeRoom: Attachment<HTMLElement> = (page) => {
    const move = () => {
      const area = document.activeElement;
      if (area?.matches("textarea")) page.scrollTop += area.getBoundingClientRect().top - page.getBoundingClientRect().top;
    };
    const size = new ResizeObserver(move);
    size.observe(page);
    page.addEventListener("focusin", move);
    return () => {
      size.disconnect();
      page.removeEventListener("focusin", move);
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
  <h1>{t("compose.title")}</h1>
  <FilePicker {letter} look="pib" />
</header>
<div class="pscroll" {@attach makeRoom}>
  <div class="strip from" role="group" aria-label={t("compose.send_from")} {@attach inSight}>
    {#each mailboxes.all as account (account.id)}
      <button
        data-on={account.id === letter.account}
        aria-pressed={account.id === letter.account}
        onclick={() => (letter.account = account.id)}
      >
        <span class="pst"><Stamp stamp={account.stamp} /></span><span>{account.name}</span>
      </button>
    {/each}
  </div>
  <div class="cflds">
    <div class="cfld">
      <span>{t("mail.from")}</span>
      <b data-out={sender.out}>{mailboxes.get(sender.shown)?.address}</b>
    </div>
    <Fields {letter} />
  </div>
  <div class="sheetbox cbody"><Writing {letter} /></div>
</div>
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
