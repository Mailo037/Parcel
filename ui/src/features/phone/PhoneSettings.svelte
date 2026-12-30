<script lang="ts">
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import { access } from "./access.svelte";
</script>

{#if access.now}
  {const on = $derived(access.now.notifications === "on")}
  <div class="may">
    <p>
      <b>{t("phone.notifications")}</b>
      <span>{on ? t("phone.notifications_on") : t("phone.notifications_off")}</span>
    </p>
    <Button onclick={() => access.notifications()}>{on ? t("phone.change") : t("phone.turn_on")}</Button>
  </div>
  {#if !access.now.onTime}
    <div class="may">
      <p>
        <b>{t("phone.on_time")}</b>
        <span>{t("phone.on_time_off")}</span>
      </p>
      <Button onclick={() => access.onTime()}>{t("phone.allow_on_time")}</Button>
    </div>
  {/if}
{/if}
