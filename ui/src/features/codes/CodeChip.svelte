<script lang="ts">
  import type { MailRow } from "$lib/api";
  import { t } from "$lib/i18n";
  import Swap from "$lib/ui/Swap.svelte";
  import CodeText from "./CodeText.svelte";
  import { codes, fresh, spelled } from "./codes.svelte";

  /** The code of a mail in a list. One tap copies it, without opening the mail. */
  let { mail }: { mail: MailRow } = $props();
</script>

{#if mail.code && fresh(mail)}
  <button
    class="codechip"
    aria-label={codes.copied === mail.id ? t("common.copied") : t("code.copy_this", { code: spelled(mail.code) })}
    title={t("code.copy")}
    onclick={() => codes.copy(mail)}
  >
    <CodeText code={mail.code} /><Swap active={codes.copied === mail.id} on="check" off="copy" />
  </button>
{/if}
