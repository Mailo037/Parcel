<script lang="ts">
  import Files from "$features/inbox/Files.svelte";
  import { longDate, t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { menuOf, remove } from "./actions";
  import Actions from "./Actions.svelte";
  import AttachedFiles from "./AttachedFiles.svelte";
  import { fresh } from "./fresh";
  import { addressed, names } from "./groups";
  import MailText from "./MailText.svelte";
  import Original from "./Original.svelte";
  import { outbox } from "./outbox.svelte";
  import StateNote from "./StateNote.svelte";
  import { whenInText } from "./times";

  const shown = $derived(outbox.selected === null ? null : outbox.shown);
</script>

<section class="panel read outbox" aria-label={t("mail.open")} data-out={shown?.entry.key !== outbox.selected} {@attach fresh}>
  {#if shown}
    {const { entry, draft, sent } = $derived(shown)}
    {const mailbox = $derived(mailboxes.get(entry.mail.account))}
    {const to = $derived(draft?.to ?? entry.mail.to)}
    {const at = $derived(entry.kind === "planned" ? entry.mail.send_at : entry.mail.sent_at)}
    <div class="tools">
      <span class="note">
        {#if entry.kind === "unanswered"}{t("schedule.no_reply_since", { when: whenInText(at, outbox.now) })}{/if}
      </span>
      <IconButton
        icon="more"
        label={t("common.more")}
        aria-haspopup="menu"
        onclick={(event) => menu.under(event.currentTarget, menuOf(entry))}
      />
      {#if entry.kind === "planned"}
        {const mail = $derived(entry.mail)}
        <IconButton icon="bin" danger label={t("common.delete")} onclick={() => remove(mail)} />
      {/if}
    </div>
    {#key entry.key}
      <div class="scroll letter" {@attach fadeEdges} {@attach holds(() => menuOf(entry))}>
        <header class="face paper" data-tone={mailbox?.stamp ?? "other"}>
          <div class="who" data-selectable>
            <strong dir="auto">{names(to)}</strong>
            {#if to.some((person) => person.name)}<span>{to.map((person) => person.address).join(", ")}</span>{/if}
            {#if draft?.cc.length}<span dir="auto">{t("schedule.cc_line", { people: addressed(draft.cc) })}</span>{/if}
            {#if draft?.bcc.length}<span dir="auto">{t("schedule.bcc_line", { people: addressed(draft.bcc) })}</span>{/if}
            <span class="via" dir="auto">
              {t("schedule.from", { mailbox: mailbox?.name ?? "", address: mailbox?.address ?? "" })}
            </span>
          </div>
          <div class="post" title={longDate(at)}>
            <Postmark date={at} />
            <span class="big"><Stamp stamp={mailbox?.stamp ?? "other"} /></span>
          </div>
        </header>
        {#if entry.kind === "planned"}<StateNote mail={entry.mail} />{/if}
        <div class="text">
          <h2 dir="auto" data-selectable>{entry.mail.subject || t("list.no_subject")}</h2>
          <MailText {draft} {sent} />
          {#if draft?.files.length}<div class="files"><AttachedFiles files={draft.files} /></div>{/if}
          {#if sent?.files.length}<div class="files"><Files mail={sent} /></div>{/if}
          <Original {draft} />
        </div>
      </div>
    {/key}
    <footer class="acts"><Actions {entry} /></footer>
  {/if}
</section>
