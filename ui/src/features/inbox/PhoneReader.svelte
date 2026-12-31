<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import { features } from "$features";
  import type { Person } from "$lib/api";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { comes } from "$lib/ui/elastic";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import ActionButtons from "./ActionButtons.svelte";
  import Address from "./Address.svelte";
  import { box } from "./box.svelte";
  import Files from "./Files.svelte";
  import MailBody from "./MailBody.svelte";
  import { archiveOrReturn, mailMenu, received } from "./menu";
  import MorePeople from "./MorePeople.svelte";
  import { recipients } from "./people";
  import PersonButton from "./PersonButton.svelte";
  import { inInbox } from "./rows";

  const mail = $derived(box.mail && box.mail.id === box.selected ? box.mail : null);
  const mailbox = $derived(mail ? mailboxes.get(mail.account) : undefined);
  const people = $derived(mail ? recipients(mail) : { first: [], rest: [] });
  const footers = features.flatMap((feature) => feature.MailFooter ?? []);
  let el: HTMLElement;

  $effect(() => {
    if (box.reading) return layers.push(() => (box.reading = false), el, true);
  });
</script>

{#snippet face({ name, address }: Person)}
  {#if name}
    <b dir="auto">{name}</b>
    <em><Address {address} /></em>
  {:else}
    <b><Address {address} /></b>
  {/if}
{/snippet}

{#snippet who(person: Person)}
  <p>
    {#if person.address}
      <PersonButton {person}>{@render face(person)}</PersonButton>
    {:else}
      {@render face(person)}
    {/if}
  </p>
{/snippet}

<section class="pg pread" bind:this={el} aria-label={t("mail.content")} data-open={box.reading} inert={!box.reading}>
  <header class="phd slim">
    <IconButton look="pib" icon="back" label={t("common.back")} onclick={() => (box.reading = false)} />
    <span class="gap"></span>
    {#if mail}
      <ActionButtons mails={[mail]} look="pib" />
      {#if received(mail)}
        <IconButton
          look="pib"
          icon={inInbox(mail) ? "archive" : "inbox"}
          label={inInbox(mail) ? t("mail.archive") : t("mail.move_to_inbox")}
          onclick={() => archiveOrReturn(mail)}
        />
      {/if}
      <IconButton
        look="pib"
        icon="star"
        active={mail.starred}
        label={mail.starred ? t("mail.unstar") : t("mail.star")}
        onclick={() => box.mark([mail], { starred: !mail.starred })}
      />
      <IconButton
        look="pib"
        icon="more"
        label={t("common.more")}
        aria-haspopup="menu"
        onclick={(event) => menu.under(event.currentTarget, mailMenu(mail))}
      />
    {/if}
  </header>
  <main class="sheetbox">
    {#if mail}
      {#key mail.id}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          class="scroll pletter"
          tabindex="0"
          {@attach comes(() => ({ x: 1 }), { parts: ":scope > *", far: 72 })}
          {@attach fadeEdges}
          {@attach holds(() => mailMenu(mail))}
        >
          <h1 dir="auto">{mail.subject || t("list.no_subject")}</h1>
          <div class="label paper" data-tone={tone(mailbox)}>
            <div>
              <span>{t("mail.from")}</span>
              {@render who(mail.from)}
            </div>
            <div>
              <span>{t("mail.to")}</span>
              <div>
                {#each people.first as person, index (index)}
                  {@render who(person)}
                {:else}
                  {#if mail.outgoing}
                    <p>{t("list.no_recipient")}</p>
                  {:else}
                    {@render who({ name: mailbox?.name ?? "", address: mailbox?.address ?? "" })}
                  {/if}
                {/each}
                <MorePeople count={people.rest.length}>
                  {#each people.rest as person, index (index)}{@render who(person)}{/each}
                </MorePeople>
              </div>
            </div>
            <div class="post">
              <span class="pst"><Stamp stamp={mailbox?.stamp ?? "other"} of={mailbox} /></span><Postmark date={mail.date} />
            </div>
          </div>
          {#if mail.files.length > 0}<div class="pfiles"><Files {mail} /></div>{/if}
          <MailBody {mail} />
        </div>
      {/key}
    {/if}
  </main>
  {#if mail && footers.length > 0}
    <footer class="pfoot">
      {#each footers as Footer, index (index)}<Footer {mail} />{/each}
    </footer>
  {/if}
</section>
