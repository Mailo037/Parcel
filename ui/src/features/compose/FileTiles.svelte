<script lang="ts">
  import { fade } from "svelte/transition";
  import { fileSize, t } from "$lib/i18n";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { fold } from "./motion";
  import type { Upload, Uploads } from "./uploads.svelte";

  let { files }: { files: Uploads } = $props();

  function remove(event: MouseEvent & { currentTarget: HTMLElement }, file: Upload) {
    // Whoever works with the keyboard goes on with the next file, or in the text.
    if (event.detail === 0) {
      const tile = event.currentTarget.closest(".file")!;
      const next = (tile.nextElementSibling ?? tile.previousElementSibling)?.querySelector<HTMLElement>("button:last-child");
      (next ?? tile.closest(".cpage")?.querySelector("textarea"))?.focus();
    }
    void files.remove(file);
  }
</script>

{#if files.list.length > 0}
  <div class="cfiles" transition:fold>
    {#each files.list as file (file)}
      {const failed = $derived(file.state === "failed")}
      <div class="file" data-failed={failed} transition:fade={{ duration: 160 }}>
        <i
          class="arrived"
          data-show={file.state === "loading"}
          role="progressbar"
          aria-label={t("compose.uploading", { name: file.name })}
          aria-valuenow={Math.round((100 * file.sent) / Math.max(1, file.size))}
          style:width="{(100 * file.sent) / Math.max(1, file.size)}%"
        ></i>
        <Icon name={file.kind === "image" ? "image" : "draft"} />
        <span title={file.name}><b><bdi>{file.name}</bdi></b>{failed ? t("compose.file_failed") : fileSize(file.size)}</span>
        {#if failed}
          <IconButton size="sm" icon="refresh" label={t("compose.retry_file", { name: file.name })} onclick={() => files.retry(file)} />
        {/if}
        <IconButton size="sm" icon="x" label={t("compose.remove_file", { name: file.name })} onclick={(event) => remove(event, file)} />
      </div>
    {/each}
  </div>
{/if}
