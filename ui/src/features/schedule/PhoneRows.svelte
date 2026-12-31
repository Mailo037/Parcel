<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { comes, leaves, unfolds } from "$lib/ui/elastic";
  import Icon from "$lib/ui/Icon.svelte";
  import Initials from "$lib/ui/Initials.svelte";
  import { begins } from "$lib/ui/scroll";
  import Swipe from "$lib/ui/Swipe.svelte";
  import { menuOf } from "./actions";
  import { failed, names, rowLabel, rowNote, rowTime, spot, troubled, type Entry } from "./groups";
  import ListEnd from "./ListEnd.svelte";
  import { outbox } from "./outbox.svelte";

  /** The lists stand beside each other in the tab bar, and below each other where the title is turned. */
  const way = () => ({ [place.axis]: place.way || 0.5 });
  /** When the whole page goes, the list goes with it. */
  const wayOut = () => (!screen.phone || mailboxes.all.length === 0 ? null : way());

  function open(entry: Entry) {
    void outbox.open(entry);
    outbox.reading = true;
  }
</script>

{#key `${place.account} ${outbox.ready}`}
  <div class="prows outbox" out:leaves|global={{ way: wayOut }} {@attach begins} {@attach comes(way, { parts: "section > *, .empty" })}>
    {#each outbox.groups as group (group.label)}
      <section>
        <h2
          in:unfolds={{ on: group.entries.every((entry) => outbox.arrived.has(entry.key)) }}
          data-leaving={group.entries.every((entry) => outbox.folded.has(entry.key))}
        >
          {group.label}
        </h2>
        {#each group.entries as entry (spot(entry))}
          {const mailbox = $derived(mailboxes.get(entry.mail.account))}
          {const first = $derived(entry.mail.to[0])}
          <Swipe arrives={outbox.arrived.has(entry.key)} leaves={outbox.folded.has(entry.key)}>
            <article class="prow" data-key={entry.key} data-leaving={outbox.folded.has(entry.key)} {@attach holds(() => menuOf(entry))}>
              <button class="hit" aria-label={rowLabel(entry, outbox.now)} onclick={() => open(entry)}></button>
              <Initials name={first?.name || first?.address || ""} tone={tone(mailbox)} />
              <div class="tx">
                <div class="l1">
                  <strong dir="auto">{t("list.to", { name: names(entry.mail.to) })}</strong>
                  <span class="ico state" data-show={troubled(entry)} data-failed={failed(entry)}><Icon name="alert" /></span>
                  <span class="ico clip" data-show={entry.kind === "planned" && entry.mail.has_files}><Icon name="clip" /></span>
                  <time class={{ tight: entry.kind === "unanswered" }}>{rowTime(entry, outbox.now)}</time>
                </div>
                <div class="l2"><span dir="auto">{entry.mail.subject || t("list.no_subject")}</span></div>
                <div class="l3" data-failed={failed(entry)}>
                  <span dir="auto">{rowNote(entry, outbox.now)}</span>
                  {#if mailbox}<b class="tag paper" data-tone={tone(mailbox)}>{mailbox.name}</b>{/if}
                </div>
              </div>
            </article>
          </Swipe>
        {/each}
      </section>
    {/each}
    <ListEnd />
  </div>
{/key}
