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
  import { glide } from "$lib/ui/scroll";
  import SnapSheet from "$lib/ui/SnapSheet.svelte";
  import FolderSheet from "./FolderSheet.svelte";
  import FolderTitle from "./FolderTitle.svelte";
  import MailboxStrip from "./MailboxStrip.svelte";
  import TabBar from "./TabBar.svelte";

  let choosing = $state(false);
  let list: HTMLElement | undefined = $state();
  const current = $derived(folder(place.folder));
  const heads = features.flatMap((feature) => feature.PhoneHead ?? []);
  const aboves = features.flatMap((feature) => feature.PhoneAbove ?? []);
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
        <FolderTitle open={choosing} bare={none} onclick={() => (choosing = true)} />
        {#each heads as Head, index (index)}<Head />{/each}
      </div>
    </header>
    {#if none}
      <main class="sheetbox"><Welcome /></main>
    {:else}
      <SnapSheet role="main" bind:box={list}>
        {#snippet above()}<MailboxStrip />{#each aboves as Above, index (index)}<Above />{/each}{/snippet}
        {#if current.List && !box.lens}{const List = $derived(current.List)}<List />{:else}<PhoneList />{/if}
      </SnapSheet>
    {/if}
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

  <TabBar covered={box.reading || box.picking} away={box.picking} onagain={() => list && glide(list, 0)} />
  <PickBar />
  <PhoneReader />
  <FolderSheet open={choosing} onclose={() => (choosing = false)} />
</div>
