<script lang="ts">
  import { features } from "$features";
  import { t } from "$lib/i18n";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { settingsSheet } from "./sheet.svelte";
</script>

<Sheet open={settingsSheet.open} label={t("settings.title")} look="ask" onclose={() => (settingsSheet.open = false)}>
  <h2>{t("settings.title")}</h2>
  {#each features as feature (feature.id)}{#if feature.Settings}<feature.Settings />{/if}{/each}
</Sheet>
