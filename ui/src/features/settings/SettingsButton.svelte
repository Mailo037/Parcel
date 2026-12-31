<script lang="ts">
  import { t } from "$lib/i18n";
  import { settings } from "$lib/state/settings.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
</script>

<!-- On the phone the settings sit at the end of the header, beside the folder name. -->
<IconButton look="ptile" icon="gear" label={t("settings.title")} onclick={() => settings.show()} />
