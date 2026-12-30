<script lang="ts">
  import { t } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import Button from "$lib/ui/Button.svelte";
  import type { IconName } from "$lib/ui/icons";
  import { changeTime, edit, remindTomorrow, sendNow, stopWaiting, writeAgain } from "./actions";
  import type { Entry } from "./groups";

  /** The big buttons below an open mail. The phone has no room for their icons. */
  let { entry }: { entry: Entry } = $props();
  const icon = (name: IconName) => (screen.phone ? undefined : name);
</script>

{#if entry.kind === "unanswered"}
  {const mail = $derived(entry.mail)}
  <Button kind="main" icon={icon("pen")} onclick={() => writeAgain(mail)}>{t("schedule.write_again")}</Button>
  <Button icon={icon("bell")} onclick={() => remindTomorrow(mail)}>{t("schedule.remind_tomorrow")}</Button>
  <Button icon={icon("check")} onclick={() => stopWaiting(mail)}>{t("schedule.stop_waiting")}</Button>
{:else}
  {const mail = $derived(entry.mail)}
  {const disabled = $derived(mail.state.kind === "sending")}
  <Button kind="main" icon={icon("pen")} {disabled} onclick={() => edit(mail)}>{t("schedule.edit")}</Button>
  {#if mail.state.kind === "failed"}
    <Button icon={icon("refresh")} onclick={() => sendNow(mail)}>{t("common.try_again")}</Button>
  {:else}
    <Button icon={icon("clock")} {disabled} onclick={(event: MouseEvent) => changeTime(mail, event.currentTarget as HTMLElement)}>
      {t("schedule.change_time")}
    </Button>
    <Button icon={icon("send")} {disabled} onclick={() => sendNow(mail)}>{t("schedule.send_now")}</Button>
  {/if}
{/if}
