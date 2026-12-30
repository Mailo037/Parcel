<script lang="ts">
  import { t } from "$lib/i18n";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { box } from "./box.svelte";
</script>

<IconButton
  look="ptile"
  icon="filter"
  active={box.unreadOnly}
  label={box.unreadOnly ? t("list.show_all") : t("list.unread_only")}
  onclick={() => (box.unreadOnly = !box.unreadOnly)}
/>
