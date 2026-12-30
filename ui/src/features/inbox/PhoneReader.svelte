<script lang="ts">
  import { features } from "$features";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { splitAddress } from "$lib/text";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { box } from "./box.svelte";
  import Files from "./Files.svelte";
  import MailBody from "./MailBody.svelte";
  import { archiveOrReturn, mailMenu } from "./menu";

  const mail = $derived(box.mail && box.mail.id === box.selected ? box.mail : null);
  const mailbox = $derived(mail ? mailboxes.get(mail.account) : undefined);
  const recipient = $derived(mail?.to[0] ?? { name: mailbox?.name ?? "", address: mailbox?.address ?? "" });
  const footers = features.flatMap((feature) => feature.MailFooter ?? []);
  let el: HTMLElement;

  $effect(() => {
    if (box.reading) return layers.push(() => (box.reading = false), el, true);
  });
</script>

<section class="pg pread" bind:this={el} aria-label={t("mail.content")} data-open={box.reading} inert={!box.reading}>
  <header class="phd slim">
    <IconButton look="pib" icon="back" label={t("common.back")} onclick={() => (box.reading = false)} />
    <span class="gap"></span>
    {#if mail}
      {#if mail.folder !== "drafts" && mail.folder !== "sent"}
        <IconButton
          look="pib"
          icon={mail.folder === "inbox" ? "archive" : "inbox"}
          label={mail.folder === "inbox" ? t("mail.archive") : t("mail.move_to_inbox")}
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
        <div class="scroll pletter" {@attach fadeEdges} {@attach holds(() => mailMenu(mail))}>
          <h1 dir="auto">{mail.subject || t("list.no_subject")}</h1>
          <div class="label paper" data-tone={mailbox?.stamp ?? "other"}>
            {#each [{ label: t("mail.from"), person: mail.from }, { label: t("mail.to"), person: recipient }] as line (line.label)}
              {const [user, server] = $derived(splitAddress(line.person.address))}
              <div>
                <span>{line.label}</span>
                <p>
                  <b dir="auto">{line.person.name || line.person.address}</b>
                  {#if line.person.name}<em><i>{user}</i><wbr /><i>{server}</i></em>{/if}
                </p>
              </div>
            {/each}
            <div class="post"><span class="pst"><Stamp stamp={mailbox?.stamp ?? "other"} /></span><Postmark date={mail.date} /></div>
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
