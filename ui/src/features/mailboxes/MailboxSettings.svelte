<script lang="ts">
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { accountMenu, addMailbox, editMailbox, helpMailbox, inTrouble, troubleShort } from ".";
</script>

<div class="boxes">
  {#each mailboxes.all as account (account.id)}
    <button
      class="boxrow"
      onclick={() => (inTrouble(account) ? helpMailbox(account) : editMailbox(account.id))}
      {@attach holds(() => accountMenu(account))}
    >
      <span class="pst"><Stamp stamp={account.stamp} of={account} /></span>
      <span>
        <b><bdi>{account.name}</bdi></b>
        {#if inTrouble(account)}<em class="bad">{troubleShort(account)}</em>{:else}<em dir="ltr">{account.address}</em>{/if}
      </span>
      <Icon name={inTrouble(account) ? "alert" : "right"} />
    </button>
  {/each}
</div>
<Button icon="plus" kind={mailboxes.all.length > 0 ? "plain" : "main"} onclick={() => addMailbox()}>{t("mailboxes.add")}</Button>
