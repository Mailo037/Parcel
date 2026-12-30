<script lang="ts">
  import { features } from "$features";
  import { longDate, t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { box } from "./box.svelte";
  import Files from "./Files.svelte";
  import MailBody from "./MailBody.svelte";
  import { archiveOrReturn, mailMenu } from "./menu";

  const mail = $derived(box.mail);
  const mailbox = $derived(mail ? mailboxes.get(mail.account) : undefined);
  const footers = features.flatMap((feature) => feature.MailFooter ?? []);
</script>

<section class="panel read" aria-label={t("mail.content")} data-out={mail !== null && mail.id !== box.selected}>
  {#if !mail}
    {#if box.ready && box.rows.length > 0}<p class="empty">{t("mail.pick")}</p>{/if}
  {:else}
    <div class="tools">
      <span class="gap"></span>
      {#if mail.folder !== "drafts" && mail.folder !== "sent"}
        <IconButton
          icon={mail.folder === "inbox" ? "archive" : "inbox"}
          label={mail.folder === "inbox" ? t("mail.archive") : t("mail.move_to_inbox")}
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
    {#key mail.id}
      <div class="scroll letter" {@attach fadeEdges} {@attach holds(() => mailMenu(mail))}>
        <header class="face paper" data-tone={mailbox?.stamp ?? "other"}>
          <div class="who" data-selectable>
            <strong><bdi>{mail.from.name || mail.from.address}</bdi></strong>
            {#if mail.from.name}<span>{mail.from.address}</span>{/if}
            <span class="via" dir="auto">
              {t("mail.to_line", {
                people: [...mail.to, ...mail.cc].map((person) => person.name || person.address).join(", ") || t("list.no_recipient"),
              })}
            </span>
          </div>
          <div class="post" title={longDate(mail.date)}>
            <Postmark date={mail.date} />
            <span class="big"><Stamp stamp={mailbox?.stamp ?? "other"} /></span>
          </div>
        </header>
        <div class="text">
          <h2 dir="auto" data-selectable>{mail.subject || t("list.no_subject")}</h2>
          <MailBody {mail} />
          {#if mail.files.length > 0}<div class="files"><Files {mail} /></div>{/if}
        </div>
      </div>
    {/key}
    {#if footers.length > 0}
      <footer class="acts">
        {#each footers as Footer, index (index)}<Footer {mail} />{/each}
      </footer>
    {/if}
  {/if}
</section>
