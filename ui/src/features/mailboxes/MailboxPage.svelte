<script lang="ts">
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import Button from "$lib/ui/Button.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { accountMenu, addMailbox } from ".";
</script>

<header class="phd">
  <div class="pbar">
    <div class="ptitle">
      <h1>{t("mailboxes.title")}</h1>
      <span>{t("mailboxes.connected", { n: mailboxes.all.length })}</span>
    </div>
  </div>
</header>
<main class="sheetbox">
  <div class="scroll cards" {@attach fadeEdges}>
    {#each mailboxes.all as account (account.id)}
      <div class="card paper" data-tone={account.stamp} {@attach holds(() => accountMenu(account))}>
        <button
          class="hit"
          aria-label={account.name}
          onclick={() => {
            place.only(account.id);
            place.go("inbox");
          }}
        ></button>
        <span class="pst"><Stamp stamp={account.stamp} /></span>
        <span><b dir="auto">{account.name}</b><em>{account.address}</em></span>
        <IconButton
          icon="more"
          label={t("mailboxes.options", { name: account.name })}
          onclick={(event) => menu.under(event.currentTarget, accountMenu(account))}
        />
      </div>
    {/each}
    <Button kind="main" icon="plus" onclick={() => addMailbox()}>{t("mailboxes.add")}</Button>
  </div>
</main>
