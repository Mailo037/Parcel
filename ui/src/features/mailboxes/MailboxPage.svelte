<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds, menu } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { accountMenu, addMailbox, helpMailbox, inTrouble, troubleShort, troubleText } from ".";
  import { OTHER } from "./connect";
  import { connect, howTo } from "./connect.svelte";
  import ProviderMark from "./ProviderMark.svelte";

  const providers = $derived([...connect.providers.filter((provider) => provider.featured && provider.id !== OTHER.id), OTHER]);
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
      <div class="card paper" data-tone={tone(account)} {@attach holds(() => accountMenu(account))}>
        <button
          class="hit"
          aria-label={account.name}
          onclick={() => {
            place.only(account.id);
            place.go("inbox");
          }}
        ></button>
        <span class="pst"><Stamp stamp={account.stamp} of={account} /></span>
        <span>
          <b><bdi>{account.name}</bdi></b><em dir="ltr">{account.address}</em>
          {#if inTrouble(account)}
            <button class="help" aria-label={troubleText(account)} onclick={() => helpMailbox(account)}>
              <Icon name="alert" /><span>{troubleShort(account)}</span>
            </button>
          {/if}
        </span>
        <IconButton
          icon="more"
          label={t("mailboxes.options", { name: account.name })}
          onclick={(event) => menu.under(event.currentTarget, accountMenu(account))}
        />
      </div>
    {/each}
    <h2>{t("mailboxes.add")}</h2>
    <div class="pprovs">
      {#each providers as provider (provider.id)}
        <button onclick={() => addMailbox(provider.id)}>
          <span class="pst"><ProviderMark {provider} /></span>
          <span><b>{provider.name || t("mailboxes.other")}</b><em>{howTo(provider)}</em></span>
          <Icon name="right" />
        </button>
      {/each}
    </div>
  </div>
</main>
