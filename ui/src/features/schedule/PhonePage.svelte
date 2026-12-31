<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import Address from "$features/inbox/Address.svelte";
  import Files from "$features/inbox/Files.svelte";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { comes } from "$lib/ui/elastic";
  import { greet } from "$lib/ui/motion/live";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { menuOf } from "./actions";
  import Actions from "./Actions.svelte";
  import AllPeople from "./AllPeople.svelte";
  import AttachedFiles from "./AttachedFiles.svelte";
  import { FEW } from "./groups";
  import MailText from "./MailText.svelte";
  import Original from "./Original.svelte";
  import { outbox } from "./outbox.svelte";
  import StateNote from "./StateNote.svelte";
  import { whenInText } from "./times";

  const shown = $derived(outbox.shown);
  /** The mail whose people are all on screen. */
  let unfolded = $state<string | null>(null);
  let el: HTMLElement;

  $effect(() => {
    if (!outbox.reading) return;
    greet(el);
    return layers.push(() => (outbox.reading = false), el, true);
  });
</script>

<section class="pg pread outbox" bind:this={el} aria-label={t("mail.content")} data-open={outbox.reading} inert={!outbox.reading}>
  {#if shown}
    {const { entry, draft, sent } = $derived(shown)}
    {const mailbox = $derived(mailboxes.get(entry.mail.account))}
    {const at = $derived(entry.kind === "planned" ? entry.mail.send_at : entry.mail.sent_at)}
    {const lines = $derived(
      [
        { label: t("mail.from"), people: [{ name: mailbox?.name ?? "", address: mailbox?.address ?? "" }] },
        { label: t("mail.to"), people: draft?.to ?? entry.mail.to },
        { label: t("schedule.cc"), people: draft?.cc ?? [] },
        { label: t("schedule.bcc"), people: draft?.bcc ?? [] },
      ].filter((line) => line.people.length > 0),
    )}
    <header class="phd slim">
      <IconButton look="pib" icon="back" label={t("common.back")} onclick={() => (outbox.reading = false)} />
      <span class="gap"></span>
      <IconButton
        look="pib"
        icon="more"
        label={t("common.more")}
        aria-haspopup="menu"
        onclick={(event) => menu.under(event.currentTarget, menuOf(entry))}
      />
    </header>
    <main class="sheetbox">
      {#key entry.key}
        <div
          class="scroll pletter"
          {@attach comes(() => ({ x: 1 }), { parts: ":scope > *", far: 72 })}
          {@attach fadeEdges}
          {@attach holds(() => menuOf(entry))}
        >
          <h1 dir="auto">{entry.mail.subject || t("list.no_subject")}</h1>
          <div class="label paper" data-tone={tone(mailbox)}>
            {#each lines as line (line.label)}
              <div>
                <span>{line.label}</span>
                <div>
                  {#each unfolded === entry.key ? line.people : line.people.slice(0, FEW) as { name, address }, index (index)}
                    <p>
                      {#if name}
                        <b dir="auto">{name}</b>
                        <em><Address {address} /></em>
                      {:else}
                        <b><Address {address} /></b>
                      {/if}
                    </p>
                  {/each}
                </div>
              </div>
            {/each}
            {#if lines.some((line) => line.people.length > FEW)}
              {const n = $derived(lines.slice(1).reduce((sum, line) => sum + line.people.length, 0))}
              <AllPeople {n} open={unfolded === entry.key} onclick={(open) => (unfolded = open ? entry.key : null)} />
            {/if}
            <div class="post"><span class="pst"><Stamp stamp={mailbox?.stamp ?? "other"} of={mailbox} /></span><Postmark date={at} /></div>
          </div>
          {#if entry.kind === "planned"}
            <StateNote mail={entry.mail} />
          {:else}
            <p class="note">{t("schedule.no_reply_since", { when: whenInText(at, outbox.now) })}</p>
          {/if}
          {#if draft?.files.length}<div class="pfiles"><AttachedFiles files={draft.files} /></div>{/if}
          {#if sent?.files.length}<div class="pfiles"><Files mail={sent} /></div>{/if}
          <MailText {draft} {sent} />
          <Original {draft} />
        </div>
      {/key}
    </main>
    <footer class="pfoot"><Actions {entry} /></footer>
  {/if}
</section>
