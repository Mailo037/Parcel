<script lang="ts">
  import { t } from "$lib/i18n";
  import { prefs, setPrefs } from "$lib/state/prefs.svelte";
  import SettingsPart from "$lib/ui/SettingsPart.svelte";
  import Toggle from "$lib/ui/Toggle.svelte";
</script>

<SettingsPart name={t("pictures.title")}>
  <Toggle on={prefs.pictures} label={t("pictures.load")} onchange={(pictures) => setPrefs({ pictures })} />
  <p class="setwhy">{t("pictures.why")}</p>
</SettingsPart>
