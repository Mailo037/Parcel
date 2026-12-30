<script lang="ts">
  import type { MailRow } from "$lib/api";
  import { t } from "$lib/i18n";
  import Swap from "$lib/ui/Swap.svelte";
  import CodeText from "./CodeText.svelte";
  import { codes, spelled } from "./codes.svelte";

  /** The code of an open mail, before its text. The whole field is the button. */
  let { mail }: { mail: MailRow } = $props();
  const copied = $derived(codes.copied === mail.id);
</script>

{#if mail.code}
  <button
    class="codeblock"
    aria-label={copied ? t("common.copied") : t("code.copy_this", { code: spelled(mail.code) })}
    onclick={() => codes.copy(mail)}
  >
    <CodeText code={mail.code} />
    <span class="codecopy" data-on={copied}>
      <Swap active={copied} on="check" off="copy" />{copied ? t("common.copied") : t("common.copy")}
    </span>
  </button>
{/if}
