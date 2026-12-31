<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { box } from "$features/inbox/box.svelte";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { prefs, setPrefs } from "$lib/state/prefs.svelte";
  import { comes, leaves, unfolds } from "$lib/ui/elastic";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { marked } from "$lib/ui/marks.svelte";
  import { settle } from "$lib/ui/recast";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import Swap from "$lib/ui/Swap.svelte";
  import Turn from "$lib/ui/Turn.svelte";
  import { changeTime, edit, menuOf, remove, stopWaiting, writeAgain } from "./actions";
  import { failed, names, rowLabel, rowNote, rowTime, spot, troubled } from "./groups";
  import ListEnd from "./ListEnd.svelte";
  import { outbox, rowOf } from "./outbox.svelte";

  const account = $derived(place.account ? mailboxes.get(place.account) : undefined);
  const title = $derived(account ? t("list.in_mailbox", { folder: t("folder.scheduled"), mailbox: account.name }) : t("folder.scheduled"));

  /** The folders and the mailboxes stand below each other in the sidebar, so their lists do too. */
  const way = () => ({ y: place.way || 0.5 });

  // The shortcuts of the inbox work on its open mail. Here nobody sees that one.
  onMount(() => box.close());

  $effect(() => {
    void outbox.entries;
    untrack(() => outbox.settle());
  });

  async function step(by: 1 | -1) {
    outbox.step(by);
    await tick();
    settle();
    if (outbox.selected) rowOf(outbox.selected)?.focus();
  }

  /** The keys of this folder. They come before the ones of the inbox and are gone with the list. */
  function keys(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (event.ctrlKey || event.metaKey || event.altKey || layers.count > 0 || target.closest("input, textarea, select")) return;
    const entry = outbox.entries.find((other) => other.key === outbox.selected);
    const planned = entry?.kind === "planned" ? entry.mail : undefined;
    const unanswered = entry?.kind === "unanswered" ? entry.mail : undefined;
    const acts: Record<string, () => void> = {
      j: () => void step(1),
      k: () => void step(-1),
      t: () => planned && changeTime(planned),
      Enter: () => (planned ? edit(planned) : unanswered && writeAgain(unanswered)),
      Delete: () => (planned ? remove(planned) : unanswered && stopWaiting(unanswered)),
    };
    const act = acts[event.key.length === 1 ? event.key.toLowerCase() : event.key];
    // Enter on another button presses that button.
    if (!act || (event.key === "Enter" && target.closest("button") && !target.closest('.row[data-on="true"]'))) return;
    event.preventDefault();
    event.stopPropagation();
    act();
  }
</script>

<svelte:window onkeydowncapture={keys} />

<main class="panel list outbox">
  <div class="head">
    <h1><Turn id={title} way={() => ({ y: place.way })}>{title}</Turn></h1>
    <span class="gap"></span>
    <IconButton
      label={prefs.density === "compact" ? t("view.use_spacious") : t("view.use_compact")}
      onclick={() =>
        setPrefs(prefs.density === "compact" ? { density: "spacious", sidebar: true } : { density: "compact", sidebar: false })}
    >
      <Swap active={prefs.density === "compact"} on="roomy" off="dense" />
    </IconButton>
  </div>
  <div class="turns">
    {#key `${place.account} ${outbox.ready}`}
      <div
        class="scroll rows"
        out:leaves={{ way }}
        {@attach comes(way, { parts: ".spot, section > *, .empty" })}
        {@attach marked(() => outbox.selected, '.row[data-on="true"]')}
        {@attach fadeEdges}
      >
        <span class="spot" aria-hidden="true"></span>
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
              {const files = $derived(entry.kind === "planned" && entry.mail.has_files)}
              <article
                class="row"
                in:unfolds|global={{ on: outbox.arrived.has(entry.key) }}
                data-key={entry.key}
                data-on={entry.key === outbox.selected}
                data-leaving={outbox.folded.has(entry.key)}
                {@attach holds(() => menuOf(entry))}
              >
                <button
                  class="hit"
                  aria-label={rowLabel(entry, outbox.now)}
                  aria-current={entry.key === outbox.selected}
                  onclick={() => outbox.open(entry)}
                ></button>
                <div class="tx">
                  <div class="l1">
                    <strong dir="auto">{t("list.to", { name: names(entry.mail.to) })}</strong>
                    <span class="ico state" data-show={troubled(entry)} data-failed={failed(entry)}><Icon name="alert" /></span>
                    <span class="ico clip tight" data-show={files}><Icon name="clip" /></span>
                    <time class={{ tight: entry.kind === "unanswered" }}>{rowTime(entry, outbox.now)}</time>
                  </div>
                  <div class="l2" dir="auto">{entry.mail.subject || t("list.no_subject")}</div>
                  <div class="l3" data-failed={failed(entry)}>
                    <span class="ico clip" data-show={files}><Icon name="clip" /></span><span dir="auto">{rowNote(entry, outbox.now)}</span>
                  </div>
                </div>
                {#if mailbox}<span class="st" title={mailbox.name}><Stamp stamp={mailbox.stamp} of={mailbox} /></span>{/if}
              </article>
            {/each}
          </section>
        {/each}
        <ListEnd />
      </div>
    {/key}
  </div>
</main>
