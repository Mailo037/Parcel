<script lang="ts">
  import { t } from "$lib/i18n";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { sheets } from "./sheets.svelte";
</script>

<Sheet open={sheets.adding} label={t("mailboxes.add")} look="conn" onclose={() => sheets.close()}>
  <h2>{t("mailboxes.add")}</h2>
</Sheet>
