<script lang="ts">
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { STAMP_NAMES } from "$lib/ui/stamps";
  import { addMailbox } from ".";
</script>

<!-- The first thing a new person sees. It takes the place of the list until there is a mailbox. -->
<div class="welcome">
  <div class="fan" aria-hidden="true">
    {#each STAMP_NAMES as stamp (stamp)}<span><Stamp {stamp} /></span>{/each}
  </div>
  <h2>{t("mailboxes.none")}</h2>
  <p>{t("mailboxes.none_text")}</p>
  <Button kind="main" icon="plus" onclick={() => addMailbox()}>{t("mailboxes.add")}</Button>
</div>
