<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import Toggle from "$lib/ui/Toggle.svelte";
  import { when, whenLabel } from "$features/schedule";
  import { desk } from "./desk.svelte";
  import { Fade } from "./fade.svelte";
  import Fields from "./Fields.svelte";
  import FilePicker from "./FilePicker.svelte";
  import { REMIND_DAYS, type Letter } from "./letter.svelte";
  import SendButton from "./SendButton.svelte";
  import Writing from "./Writing.svelte";

  let { letter }: { letter: Letter } = $props();
  const id = $props.id();
  const sender = new Fade(() => letter.account);
  const time = new Fade(() => letter.at);
  const mailbox = $derived(mailboxes.get(sender.shown));

  const pickSender = (event: MouseEvent & { currentTarget: HTMLElement }) => (desk.picking = event.currentTarget);
  const pickTime = (event: MouseEvent & { currentTarget: HTMLElement }) =>
    when.ask(event.currentTarget, { mode: "send", at: letter.leavesAt, answer: (at) => (letter.at = at) });
</script>

<header class="face paper" data-tone={tone(mailboxes.get(letter.account))}>
  <div class="cflds">
    <div class="cfld">
      <span id="{id}-from">{t("mail.from")}</span>
      <button
        class="pick"
        id="{id}-pick"
        aria-labelledby="{id}-from {id}-pick"
        aria-haspopup="menu"
        data-out={sender.out}
        onclick={pickSender}
      >
        <b dir="auto">{mailbox?.name}</b><em dir="ltr">{mailbox?.address}</em><Icon name="down" />
      </button>
    </div>
    <Fields {letter} />
  </div>
  <button
    class="big"
    aria-label={t("compose.change_sender")}
    title={t("compose.change_sender")}
    aria-haspopup="menu"
    data-out={sender.out}
    onclick={pickSender}
  >
    <Stamp stamp={mailbox?.stamp ?? "other"} of={mailbox} />
  </button>
</header>
<div class="cbody"><Writing {letter} /></div>
<footer class="acts">
  <FilePicker {letter} look="ib" />
  <Toggle on={letter.remind} label={t("compose.remind", { n: REMIND_DAYS })} onchange={(on) => (letter.remind = on)} />
  <span class="gap"></span>
  <Button icon="clock" aria-haspopup="dialog" data-out={time.out} onclick={pickTime}>
    {time.shown === null ? t("compose.later") : whenLabel(time.shown, desk.now)}
  </Button>
  <SendButton {letter} />
</footer>
<IconButton
  look="ib closeb"
  icon="x"
  label={t(letter.planned && letter.at !== null ? "compose.close_planned" : "compose.close")}
  onclick={() => desk.close()}
/>
