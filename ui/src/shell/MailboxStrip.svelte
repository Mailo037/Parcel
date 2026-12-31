<script lang="ts">
  import { accountMenu } from "$features/mailboxes";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import AllStamp from "$lib/ui/AllStamp.svelte";
  import { marked } from "$lib/ui/marks.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
</script>

<!-- With one mailbox, all mail is its mail: there is nothing to choose. -->
{#if mailboxes.all.length > 1}
  <div class="strip" role="group" aria-label={t("mailboxes.title")} {@attach marked(() => place.account)}>
    <span class="spot" aria-hidden="true"></span>
    <button data-on={place.account === null} aria-pressed={place.account === null} onclick={() => place.only(null)}>
      <AllStamp /><span>{t("mailboxes.all_short")}</span>
    </button>
    {#each mailboxes.all as account (account.id)}
      <button
        data-on={place.account === account.id}
        aria-pressed={place.account === account.id}
        onclick={() => place.only(place.account === account.id ? null : account.id)}
        {@attach holds(() => accountMenu(account))}
      >
        <span class="pst"><Stamp stamp={account.stamp} of={account} /></span><span>{account.name}</span>
      </button>
    {/each}
  </div>
{/if}
