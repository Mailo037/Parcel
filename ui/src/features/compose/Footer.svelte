<script lang="ts">
  import type { MailRow } from "$lib/api";
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import { desk } from "./desk.svelte";

  let { mail }: { mail: MailRow } = $props();
</script>

{#if mail.folder === "drafts"}
  <Button kind="main" icon="pen" onclick={() => desk.goOn(mail)}>{t("compose.go_on")}</Button>
{:else}
  <Button kind="main" icon="reply" onclick={() => desk.write({ answer: { mail: mail.id, how: "reply" } })}>{t("compose.reply")}</Button>
  <Button icon="forward" onclick={() => desk.write({ answer: { mail: mail.id, how: "forward" } })}>{t("compose.forward")}</Button>
{/if}
