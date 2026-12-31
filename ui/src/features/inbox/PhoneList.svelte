<script lang="ts">
  import { folder } from "$features";
  import MailboxNote from "$features/mailboxes/MailboxNote.svelte";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Initials from "$lib/ui/Initials.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import { box } from "./box.svelte";
  import ListEnd from "./ListEnd.svelte";
  import { mailMenu } from "./menu";
  import { faceName, grouped, rowLabel, rowName, rowTime } from "./rows";

  const current = $derived(folder(place.folder));
  const groups = $derived(grouped(box.rows));
</script>

<div class="scroll prows" data-out={!box.ready} {@attach fadeEdges}>
  <MailboxNote />
  {#each groups as group (group.label)}
    <section>
      <h2>{group.label}</h2>
      {#each group.rows as row (row.id)}
        {const mailbox = $derived(mailboxes.get(row.account))}
        <article
          class="prow"
          data-un={row.unread}
          data-mail={row.id}
          data-leaving={box.leaving.has(row.id)}
          {@attach holds(() => mailMenu(row))}
        >
          <button class="hit" aria-label={rowLabel(row)} onclick={() => box.show(row)}></button>
          <Initials name={faceName(row)} tone={mailbox?.stamp ?? "other"} />
          <div class="tx">
            <div class="l1">
              <strong dir="auto">{rowName(row)}</strong>
              <span class="ico" data-show={row.starred}><Icon name="star" /></span>
              <span class="ico clip" data-show={row.has_files}><Icon name="clip" /></span>
              <time datetime={new Date(row.date).toISOString()}>{rowTime(row)}</time>
            </div>
            <div class="l2"><span dir="auto">{row.subject || t("list.no_subject")}</span><i class="dot" data-show={row.unread}></i></div>
            <div class="l3">
              <span dir="auto">{row.snippet}</span>{#if mailbox}<b class="tag paper" data-tone={mailbox.stamp}>{mailbox.name}</b>{/if}
            </div>
          </div>
        </article>
      {/each}
    </section>
  {/each}
  <ListEnd empty={box.unreadOnly ? t("empty.unread") : t(current.empty)} />
</div>
