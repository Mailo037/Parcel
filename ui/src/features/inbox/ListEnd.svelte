<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { errorText } from "$lib/state/notices.svelte";
  import { place } from "$lib/state/place.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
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

  /** Each says by itself when it fails again. */
  const again = () => {
    void mailboxes.refresh().catch(() => {});
    void box.load();
  };

  const first = $derived(mailboxes.firstDownload(place.account));
</script>

{#if box.next}
  <!-- Seen anew with every list, so that it also goes on after a lost connection. -->
  {#key box.rows}<div class="further" {@attach whenSeen}></div>{/key}
{:else if box.ready && box.rows.length === 0 && mailboxes.failed}
  <div class="nofind" role="status">
    <p>{errorText(mailboxes.failed)}</p>
    <Button icon="refresh" onclick={again}>{t("common.try_again")}</Button>
  </div>
{:else if box.ready && box.rows.length === 0 && mailboxes.loaded}
  {#if first}
    <div class="nofind" role="status">
      <Spinner />
      <p>{t("mailboxes.loading")}</p>
    </div>
  {:else if box.failed}
    <div class="nofind"><Button icon="refresh" onclick={() => box.load()}>{t("common.try_again")}</Button></div>
  {:else if empty}
    <p class="empty">{empty}</p>
  {/if}
{/if}
