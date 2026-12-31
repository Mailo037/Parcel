<script lang="ts">
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { place } from "$lib/state/place.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { folder } from "$features";
  import { box } from "./box.svelte";
</script>

<!-- Without a mailbox there is nothing to filter. -->
<IconButton
  look="ptile"
  icon="filter"
  active={box.unreadOnly}
  data-show={mailboxes.all.length > 0 && !box.lens && !folder(place.folder).List}
  label={box.unreadOnly ? t("list.show_all") : t("list.unread_only")}
  onclick={() => (box.unreadOnly = !box.unreadOnly)}
/>
