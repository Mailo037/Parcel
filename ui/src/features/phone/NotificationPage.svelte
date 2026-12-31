<script lang="ts">
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import SettingRow from "$lib/ui/SettingRow.svelte";
  import { access } from "./access.svelte";
</script>

{#if access.now}
  <div class="setpart">
    {const on = $derived(access.now.notifications === "on")}
    <SettingRow label={t("phone.notifications")} text={on ? t("phone.notifications_on") : t("phone.notifications_off")}>
      <Button onclick={() => access.notifications()}>{on ? t("phone.change") : t("phone.turn_on")}</Button>
    </SettingRow>
    {#if !access.now.onTime}
      <SettingRow label={t("phone.on_time")} text={t("phone.on_time_off")}>
        <Button onclick={() => access.onTime()}>{t("phone.allow_on_time")}</Button>
      </SettingRow>
    {/if}
  </div>
{/if}
