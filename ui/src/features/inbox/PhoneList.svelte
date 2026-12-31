<script lang="ts">
  import { tick } from "svelte";
  import { tone } from "$lib/ui/stamps";
  import { fade } from "svelte/transition";
  import { features, folder } from "$features";
  import MailboxNote from "$features/mailboxes/MailboxNote.svelte";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { prefs } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { comes, leaves, unfolds } from "$lib/ui/elastic";
  import Icon from "$lib/ui/Icon.svelte";
  import Initials from "$lib/ui/Initials.svelte";
  import Marked from "$lib/ui/Marked.svelte";
  import PullRefresh from "$lib/ui/PullRefresh.svelte";
  import { begins } from "$lib/ui/scroll";
  import Swipe from "$lib/ui/Swipe.svelte";
  import { box } from "./box.svelte";
  import ListEnd from "./ListEnd.svelte";
  import { mailMenu } from "./menu";
  import { rowOf } from "./open";
  import { cameBack, faceName, grouped, rowLabel, rowName, rowTime, spot, standsAt } from "./rows";
  import { swipeAction } from "./swipes";

  const extras = features.flatMap((feature) => feature.RowExtra ?? []);
  const current = $derived(folder(place.folder));
  const groups = $derived(box.lens?.groups?.(box.rows) ?? grouped(box.rows, box.shown, box.now));
  const marks = $derived(box.lens?.marks ?? []);

  // Something goes on with this row. It gets the keyboard, after what lay above the list has given it back.
  $effect(() => {
    const pointed = box.pointed ?? box.held;
    if (pointed === null) return;
    void tick().then(() => {
      rowOf(pointed)?.focus({ preventScroll: true });
      box.pointed = box.held = null;
    });
  });

  /** The folders stand beside each other in the tab bar, so their lists do too, but not when the title is turned. */
  let far = $state(0);
  $effect(() => {
    if (box.ready) place.unseen = false;
  });
  const way = () => (box.turn.way === 0 ? { y: 0.5 } : { [place.axis]: box.turn.way });
  /** Another kind of list may take over, and `box.turn` knows nothing of it. When the whole page goes, the list goes with it. */
  const wayOut = () => {
    if (place.unseen || !screen.phone || mailboxes.all.length === 0) return null;
    return folder(place.folder).List ? { [place.axis]: place.way || 0.5 } : way();
  };
</script>

<PullRefresh busy={box.refreshing} act={() => box.refresh()} bind:far />
{#if box.lens?.Head}{const Head = $derived(box.lens.Head)}<Head />{/if}
{#key box.turn}
  <div
    class="prows"
    style:transform={far > 0 ? `translateY(${far}px)` : null}
    data-out={box.ready ? undefined : place.unseen ? "unseen" : true}
    out:leaves|global={{ way: wayOut }}
    {@attach begins}
    {@attach comes(way, { parts: "section > *, .empty" })}
  >
    <MailboxNote />
    {#each groups as group (group.label)}
      <section>
        <h2
          in:unfolds={{ on: group.rows.every((row) => box.arrived.has(row.id)) }}
          data-leaving={group.rows.every((row) => box.leaving.has(row.id))}
        >
          {group.label}
        </h2>
        {#each group.rows as row (spot(row, box.shown))}
          {const mailbox = $derived(mailboxes.get(row.account))}
          {const picked = $derived(box.picks.has(row.id))}
          <Swipe
            arrives={box.arrived.has(row.id)}
            leaves={box.leaving.has(row.id)}
            left={box.picking ? undefined : swipeAction(row, prefs.swipeLeft)}
            right={box.picking ? undefined : swipeAction(row, prefs.swipeRight)}
          >
            <article
              class="prow"
              data-un={row.unread}
              data-mail={row.id}
              data-picked={picked}
              data-leaving={box.leaving.has(row.id)}
              {@attach holds(() => {
                if (!box.picking) return mailMenu(row);
                box.pick(row);
                return [];
              })}
            >
              <button
                class="hit"
                aria-label={rowLabel(row, box.shown, box.now)}
                aria-pressed={box.picking ? picked : undefined}
                onclick={() => (box.picking ? box.pick(row) : box.open(row))}
              ></button>
              <button class="facehit" tabindex="-1" aria-hidden="true" onclick={() => box.pick(row)}>
                <Initials name={faceName(row)} tone={tone(mailbox)} /><span class="ini tick" data-on={picked}>
                  {#if picked}<span out:fade={{ duration: 160 }}><Icon name="check" /></span>{/if}
                </span>
              </button>
              <div class="tx">
                <div class="l1">
                  <strong dir="auto"><Marked text={rowName(row)} words={marks} /></strong>
                  <span class="ico" data-show={row.starred}><Icon name="star" /></span>
                  <span class="ico returned" data-show={cameBack(row, box.shown)}><Icon name="clock" /></span>
                  <span class="ico clip" data-show={row.has_files}><Icon name="clip" /></span>
                  <time datetime={new Date(standsAt(row, box.shown)).toISOString()}>{rowTime(row, box.shown, box.now)}</time>
                </div>
                <div class="l2">
                  <span dir="auto"><Marked text={row.subject || t("list.no_subject")} words={row.subject ? marks : []} /></span><i
                    class="dot"
                    data-show={row.unread}
                  ></i>
                </div>
                <div class="l3">
                  <span dir="auto"><Marked text={row.snippet} words={marks} /></span>
                  {#each extras as Extra, index (index)}<Extra mail={row} />{/each}
                  {#if mailbox}<b class="tag paper" data-tone={tone(mailbox)}>{mailbox.name}</b>{/if}
                </div>
              </div>
            </article>
          </Swipe>
        {/each}
      </section>
    {/each}
    <ListEnd empty={box.lens?.empty ?? (box.unreadOnly ? t("empty.unread") : t(current.empty))} />
  </div>
{/key}
