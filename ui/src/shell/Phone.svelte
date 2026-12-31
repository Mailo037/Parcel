<script lang="ts">
  import { features, folder, pages } from "$features";
  import { box } from "$features/inbox/box.svelte";
  import PhoneList from "$features/inbox/PhoneList.svelte";
  import PickBar from "$features/inbox/PickBar.svelte";
  import PhoneReader from "$features/inbox/PhoneReader.svelte";
  import Welcome from "$features/mailboxes/Welcome.svelte";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { place } from "$lib/state/place.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Turn from "$lib/ui/Turn.svelte";
  import FolderSheet from "./FolderSheet.svelte";
  import MailboxStrip from "./MailboxStrip.svelte";
  import TabBar from "./TabBar.svelte";

  let choosing = $state(false);
  const current = $derived(folder(place.folder));
  const account = $derived(place.account ? mailboxes.get(place.account) : undefined);
  const status = $derived(current.status?.(place.account) ?? "");
  const heads = features.flatMap((feature) => feature.PhoneHead ?? []);
  /** Nothing to filter, to count or to list yet. */
  const none = $derived(mailboxes.loaded && mailboxes.all.length === 0);
  const places = ["mail", ...pages.map((page) => page.id)];
  /** The pages stand beside each other, in the order of their tabs. */
  const side = (page: string) => Math.sign(places.indexOf(page) - places.indexOf(place.page));
</script>

<div class="ph" data-reading={box.reading}>
  <section
    class="pg plist"
    aria-label={t(current.name)}
    data-shown={place.page === "mail"}
    style:--side={side("mail")}
    inert={place.page !== "mail" || box.reading}
  >
    <header class="phd">
      <div class="pbar">
        <button class="ptitle" aria-expanded={choosing} aria-label={t("nav.choose_folder")} onclick={() => (choosing = true)}>
          <h1><Turn id={place.folder} way={() => (place.unseen ? null : { x: place.way })}>{t(current.name)}<Icon name="down" /></Turn></h1>
          {#if !none}<span>{account ? t("list.mailbox_status", { mailbox: account.name, status }) : status}</span>{/if}
        </button>
        {#if !none}{#each heads as Head, index (index)}<Head />{/each}{/if}
      </div>
      {#if !none}<MailboxStrip />{/if}
    </header>
    <main class="sheetbox">
      {#if none}<Welcome />{:else if current.List}{const List = $derived(current.List)}<List />{:else}<PhoneList />{/if}
    </main>
  </section>

  {#each pages as page (page.id)}
    <section
      class="pg plist"
      aria-label={t(page.name)}
      data-shown={place.page === page.id}
      style:--side={side(page.id)}
      inert={place.page !== page.id}
    >
      <page.Body />
    </section>
  {/each}

  <TabBar covered={box.reading || box.picking} away={box.picking} />
  <PickBar />
  <PhoneReader />
  <FolderSheet open={choosing} onclose={() => (choosing = false)} />
</div>
