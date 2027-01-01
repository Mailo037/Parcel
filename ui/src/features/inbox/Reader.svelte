<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import { features } from "$features";
  import { longDate, t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { comes, leaves } from "$lib/ui/elastic";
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

  /** Nothing is open, so the list takes the room. While another list loads, the panel stays as it was. */
  let away = $state(false);
  $effect.pre(() => {
    if (box.selected !== null) away = false;
    else if (box.ready) away = true;
  });

  const mail = $derived(box.mail);
  const mailbox = $derived(mail ? mailboxes.get(mail.account) : undefined);
  const people = $derived(mail ? recipients(mail) : { first: [], rest: [] });
  const footers = features.flatMap((feature) => feature.MailFooter ?? []);
  /** The next mail stands below this one in the list, so it comes from there. */
  const way = () => ({ y: box.mailWay || 0.5 });
  /** The words around the people, so that every one of them can be a button. */
  const toLine = $derived(t("mail.to_line", { people: "\u0000" }).split("\u0000"));
</script>

<section class="panel read" aria-label={t("mail.content")} data-out={mail !== null && mail.id !== box.selected} data-away={away}>
  {#if !mail}
    {#if box.ready && box.rows.length > 0}<p class="empty">{t("mail.pick")}</p>{/if}
  {:else}
    <div class="tools">
      <span class="gap"></span>
      <ActionButtons mails={[mail]} />
      {#if received(mail)}
        <IconButton
          icon={inInbox(mail) ? "archive" : "inbox"}
          label={inInbox(mail) ? t("mail.archive") : t("mail.move_to_inbox")}
          onclick={() => archiveOrReturn(mail)}
        />
      {/if}
      <IconButton
        icon="star"
        active={mail.starred}
        label={mail.starred ? t("mail.unstar") : t("mail.star")}
        onclick={() => box.mark([mail], { starred: !mail.starred })}
      />
      <IconButton
        icon="more"
        label={t("common.more")}
        aria-haspopup="menu"
        onclick={(event) => menu.under(event.currentTarget, mailMenu(mail))}
      />
      <IconButton icon="bin" danger label={t("common.delete")} onclick={() => box.remove(mail)} />
    </div>
    <div class="turns">
      {#key mail.id}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          class="scroll letter"
          tabindex="0"
          out:leaves={{ way }}
          {@attach comes(way, { parts: ":scope > *", far: 40 })}
          {@attach fadeEdges}
          {@attach holds(() => mailMenu(mail))}
        >
          <header class="face paper" data-tone={tone(mailbox)}>
            <div class="who" data-selectable>
              <PersonButton person={mail.from}>
                {#if mail.from.name}
                  <strong><bdi>{mail.from.name}</bdi></strong>
                  <span><Address address={mail.from.address} /></span>
                {:else}
                  <strong><Address address={mail.from.address} /></strong>
                {/if}
              </PersonButton>
              <div class="via" dir="auto">
                {#if people.first.length === 0}
                  {t("mail.to_line", { people: t("list.no_recipient") })}
                {:else}
                  {toLine[0]}{#each people.first as person, index (index)}{#if index > 0},{" "}{/if}<PersonButton {person}>
                      <bdi>{person.name || person.address}</bdi>
                    </PersonButton>{/each}{toLine[1]}
                {/if}
                <MorePeople count={people.rest.length}>
                  {#each people.rest as person, index (index)}{#if index > 0},{" "}{/if}<PersonButton {person}>
                      <bdi>{person.name || person.address}</bdi>
                    </PersonButton>{/each}
                </MorePeople>
              </div>
            </div>
            <div class="post" title={longDate(mail.date)}>
              <Postmark date={mail.date} />
              <span class="big"><Stamp stamp={mailbox?.stamp ?? "other"} of={mailbox} /></span>
            </div>
          </header>
          <div class="text">
            <h2 dir="auto" data-selectable>{mail.subject || t("list.no_subject")}</h2>
            <MailBody {mail} />
            {#if mail.files.length > 0}<div class="files"><Files {mail} /></div>{/if}
          </div>
        </div>
      {/key}
    </div>
    {#if footers.length > 0}
      <footer class="acts">
        {#each footers as Footer, index (index)}<Footer {mail} />{/each}
      </footer>
    {/if}
  {/if}
</section>
