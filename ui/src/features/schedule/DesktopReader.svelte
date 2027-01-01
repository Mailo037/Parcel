<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import Address from "$features/inbox/Address.svelte";
  import Files from "$features/inbox/Files.svelte";
  import type { Person } from "$lib/api";
  import { longDate, t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { comes, leaves } from "$lib/ui/elastic";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { menuOf, remove } from "./actions";
  import Actions from "./Actions.svelte";
  import AllPeople from "./AllPeople.svelte";
  import AttachedFiles from "./AttachedFiles.svelte";
  import { addressed, FEW, names } from "./groups";
  import MailText from "./MailText.svelte";
  import Original from "./Original.svelte";
  import { outbox } from "./outbox.svelte";
  import StateNote from "./StateNote.svelte";
  import { whenInText } from "./times";

  /** Nothing is open, so the list takes the room, as in the other folders. */
  let away = $state(false);
  $effect.pre(() => {
    if (outbox.selected !== null) away = false;
    else if (outbox.ready) away = true;
  });

  const shown = $derived(outbox.selected === null ? null : outbox.shown);
  /** The mail whose people are all on screen. */
  let unfolded = $state<string | null>(null);
  const some = (people: Person[], key: string) => (unfolded === key ? people : people.slice(0, FEW));
  /** The next mail stands below this one in the list, so it comes from there. */
  const way = () => ({ y: outbox.way || 0.5 });
</script>

<section class="panel read outbox" aria-label={t("mail.content")} data-out={shown?.entry.key !== outbox.selected} data-away={away}>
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
    <div class="turns">
      {#key entry.key}
        <div
          class="scroll letter"
          out:leaves={{ way }}
          {@attach comes(way, { parts: ":scope > *", far: 40 })}
          {@attach fadeEdges}
          {@attach holds(() => menuOf(entry))}
        >
          <header class="face paper" data-tone={tone(mailbox)}>
            <div class="who" data-selectable>
              {const cc = $derived(draft?.cc ?? [])}
              {const bcc = $derived(draft?.bcc ?? [])}
              {const main = $derived(to.slice(0, FEW))}
              <strong dir="auto">{names(main)}</strong>
              {#if unfolded === entry.key}
                {#each to as person, index (index)}<span dir="auto">{addressed([person])}</span>{/each}
              {:else if main.some((person) => person.name)}
                {#each main as person, index (index)}
                  <span><Address address={person.address} /></span>
                {/each}
              {/if}
              {#if cc.length}<span dir="auto">{t("schedule.cc_line", { people: addressed(some(cc, entry.key)) })}</span>{/if}
              {#if bcc.length}<span dir="auto">{t("schedule.bcc_line", { people: addressed(some(bcc, entry.key)) })}</span>{/if}
              {#if [to, cc, bcc].some((people) => people.length > FEW)}
                <AllPeople
                  n={to.length + cc.length + bcc.length}
                  open={unfolded === entry.key}
                  onclick={(open) => (unfolded = open ? entry.key : null)}
                />
              {/if}
              <span class="via" dir="auto">
                {t("schedule.from", { mailbox: mailbox?.name ?? "", address: mailbox?.address ?? "" })}
              </span>
            </div>
            <div class="post" title={longDate(at)}>
              <Postmark date={at} />
              <span class="big"><Stamp stamp={mailbox?.stamp ?? "other"} of={mailbox} /></span>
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
    </div>
    <footer class="acts"><Actions {entry} /></footer>
  {/if}
</section>
