<script lang="ts">
  import { tick } from "svelte";
  import type { MailRow } from "$lib/api";
  import { features, folder } from "$features";
  import MailboxNote from "$features/mailboxes/MailboxNote.svelte";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { prefs, setPrefs } from "$lib/state/prefs.svelte";
  import { comes, leaves, unfolds } from "$lib/ui/elastic";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Marked from "$lib/ui/Marked.svelte";
  import { marked } from "$lib/ui/marks.svelte";
  import { settle } from "$lib/ui/recast";
  import { fadeEdges } from "$lib/ui/scroll";
  import Spinner from "$lib/ui/Spinner.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import Swap from "$lib/ui/Swap.svelte";
  import Turn from "$lib/ui/Turn.svelte";
  import { box } from "./box.svelte";
  import ListEnd from "./ListEnd.svelte";
  import { mailMenu } from "./menu";
  import { rowOf } from "./open";
  import { cameBack, grouped, rowLabel, rowName, rowTime, spot, standsAt } from "./rows";

  const extras = features.flatMap((feature) => feature.RowExtra ?? []);
  const current = $derived(folder(place.folder));
  const account = $derived(place.account ? mailboxes.get(place.account) : undefined);
  const title = $derived(
    box.lens
      ? box.lens.title
      : !account
        ? t(current.name)
        : place.folder === "inbox"
          ? account.name
          : t("list.in_mailbox", { folder: t(current.name), mailbox: account.name }),
  );
  const groups = $derived(box.lens?.groups?.(box.rows) ?? grouped(box.rows, box.shown, box.now));
  const marks = $derived(box.lens?.marks ?? []);
  /** The folders stand below each other in the sidebar, so their lists do too. */
  const way = () => ({ y: box.turn.way || 0.5 });

  // A shortcut chose a row. It comes into view and gets the keyboard.
  $effect(() => {
    if (box.pointed === null) return;
    const hit = rowOf(box.pointed);
    settle();
    hit?.focus({ preventScroll: true });
    hit?.parentElement?.scrollIntoView({ block: "nearest" });
    box.pointed = null;
  });
  $effect(() => {
    if (box.held === null) return;
    rowOf(box.held)?.focus({ preventScroll: true });
    box.held = null;
  });

  /** Enter goes on into the mail, so that the keys scroll it. A click leaves the keyboard in the list. */
  async function open(event: MouseEvent, row: MailRow) {
    if (!(await box.open(row)) || event.detail > 0 || box.selected !== row.id) return;
    await tick();
    document.querySelector<HTMLElement>(".read .letter:not([inert])")?.focus({ preventScroll: true });
  }
</script>

<main class="panel list">
  <div class="head">
    <h1><Turn id={title} way={() => ({ y: place.way })}>{title}</Turn></h1>
    <span class="gap"></span>
    <IconButton label={t("list.refresh")} onclick={() => box.refresh()}>
      {#if box.refreshing}<Spinner />{:else}<Icon name="refresh" />{/if}
    </IconButton>
    {#if !box.lens}
      <IconButton
        icon="filter"
        active={box.unreadOnly}
        label={box.unreadOnly ? t("list.show_all") : t("list.unread_only")}
        onclick={() => (box.unreadOnly = !box.unreadOnly)}
      />
    {/if}
    <IconButton
      label={prefs.density === "compact" ? t("view.use_spacious") : t("view.use_compact")}
      onclick={() =>
        setPrefs(prefs.density === "compact" ? { density: "spacious", sidebar: true } : { density: "compact", sidebar: false })}
    >
      <Swap active={prefs.density === "compact"} on="roomy" off="dense" />
    </IconButton>
  </div>
  <MailboxNote />
  {#if box.lens?.Head}{const Head = $derived(box.lens.Head)}<Head />{/if}
  <div class="turns">
    {#key box.turn}
      <div
        class="scroll rows"
        data-out={!box.ready}
        out:leaves={{ way }}
        {@attach comes(way, { parts: ".spot, section > *, .empty" })}
        {@attach marked(() => box.selected, '.row[data-on="true"]:not([data-leaving="true"])')}
        {@attach fadeEdges}
      >
        <span class="spot" aria-hidden="true"></span>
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
              <article
                class="row"
                in:unfolds|global={{ on: box.arrived.has(row.id) }}
                data-on={row.id === box.selected}
                data-un={row.unread}
                data-leaving={box.leaving.has(row.id)}
                data-mail={row.id}
                {@attach holds(() => mailMenu(row))}
              >
                <button
                  class="hit"
                  aria-label={rowLabel(row, box.shown, box.now)}
                  aria-current={row.id === box.selected}
                  onclick={(event) => open(event, row)}
                ></button>
                <div class="tx">
                  <div class="l1">
                    <strong dir="auto"><Marked text={rowName(row)} words={marks} /></strong>
                    <span class="ico" data-show={row.starred}><Icon name="star" /></span>
                    <span class="ico returned" data-show={cameBack(row, box.shown)}><Icon name="clock" /></span>
                    <span class="ico clip tight" data-show={row.has_files}><Icon name="clip" /></span>
                    <time datetime={new Date(standsAt(row, box.shown)).toISOString()}>{rowTime(row, box.shown, box.now)}</time>
                  </div>
                  <div class="l2" dir="auto"><Marked text={row.subject || t("list.no_subject")} words={row.subject ? marks : []} /></div>
                  <div class="l3">
                    <span class="ico clip" data-show={row.has_files}><Icon name="clip" /></span><span dir="auto">
                      <Marked text={row.snippet} words={marks} />
                    </span>
                    {#each extras as Extra, index (index)}<Extra mail={row} />{/each}
                  </div>
                </div>
                {#if mailbox}<span class="st" title={mailbox.name}><Stamp stamp={mailbox.stamp} of={mailbox} /></span>{/if}
              </article>
            {/each}
          </section>
        {/each}
        <ListEnd empty={box.lens?.empty ?? (box.unreadOnly ? t("empty.unread") : t(current.empty))} />
      </div>
    {/key}
  </div>
</main>
