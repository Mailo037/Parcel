<script lang="ts">
  import type { FolderRole } from "$lib/api";
  import { number, t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import ActionButtons from "./ActionButtons.svelte";
  import { box } from "./box.svelte";
  import { movable } from "./menu";
  import { inInbox } from "./rows";

  /** What can be done with several chosen mails. It takes the place of the tab bar, where the thumb already is. */
  let mails = $state.raw(box.picked);
  // The bar stays as it was while it goes away.
  $effect.pre(() => {
    if (box.picking) mails = box.picked;
  });
  const moving = $derived(mails.filter(movable));
  /** With mail from several folders, what still lies in the inbox decides. */
  const fromInbox = $derived(moving.some(inInbox));
  const unread = $derived(mails.some((mail) => mail.unread));
  const starred = $derived(mails.every((mail) => mail.starred));

  $effect(() => {
    if (box.picking) return layers.push(() => box.pickNone(), undefined, true);
  });

  /** Everything that was chosen is done with afterwards. */
  function all(work: Promise<void>) {
    box.pickNone();
    void work.catch((error: unknown) => notices.fail(error));
  }
  function move() {
    const to: FolderRole = fromInbox ? "archive" : "inbox";
    all(box.move(moving, to, fromInbox ? t("mail.archived") : t("mail.moved_to_inbox")));
  }
</script>

<div class="ptabs picks" role="toolbar" aria-label={t("mail.selected", { n: mails.length })} data-away={!box.picking} inert={!box.picking}>
  <div class="pickbar">
    <IconButton look="pib" icon="x" label={t("common.cancel")} onclick={() => box.pickNone()} />
    <b role="status" aria-label={t("mail.selected", { n: mails.length })}>{number(mails.length)}</b>
    <ActionButtons {mails} look="pib" />
    {#if moving.length > 0}
      <IconButton
        look="pib"
        icon={fromInbox ? "archive" : "inbox"}
        label={fromInbox ? t("mail.archive") : t("mail.move_to_inbox")}
        onclick={move}
      />
    {/if}
    <IconButton
      look="pib"
      icon="star"
      active={starred}
      label={starred ? t("mail.unstar") : t("mail.star")}
      onclick={() => all(box.mark(mails, { starred: !starred }))}
    />
    <IconButton
      look="pib"
      icon={unread ? "mailopen" : "mail"}
      label={unread ? t("mail.mark_read") : t("mail.mark_unread")}
      onclick={() => all(box.mark(mails, { unread: !unread }))}
    />
    <IconButton look="pib" icon="bin" danger label={t("common.delete")} onclick={() => box.remove(mails)} />
  </div>
</div>
