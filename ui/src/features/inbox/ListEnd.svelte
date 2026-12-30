<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { addMailbox } from "$features/mailboxes";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { box } from "./box.svelte";

  /** What stands below the rows: older mail that loads by itself, or why there is nothing. */
  let { empty }: { empty: string } = $props();

  const whenSeen: Attachment<HTMLElement> = (el) => {
    const observer = new IntersectionObserver((entries) => entries.some((entry) => entry.isIntersecting) && void box.more(), {
      rootMargin: "400px",
    });
    observer.observe(el);
    return () => observer.disconnect();
  };
</script>

{#if box.next}
  {#key box.next}<div class="further" {@attach whenSeen}></div>{/key}
{:else if box.ready && box.rows.length === 0}
  {#if mailboxes.loaded && mailboxes.all.length === 0}
    <div class="nofind">
      <p>{t("mailboxes.none")}</p>
      <Button kind="main" icon="plus" onclick={() => addMailbox()}>{t("mailboxes.add")}</Button>
    </div>
  {:else if box.failed}
    <div class="nofind"><Button icon="refresh" onclick={() => box.load()}>{t("common.try_again")}</Button></div>
  {:else}
    <p class="empty">{empty}</p>
  {/if}
{/if}
