<script lang="ts">
  import type { DraftFile } from "$lib/api";
  import { fileSize } from "$lib/i18n";
  import Icon from "$lib/ui/Icon.svelte";

  let { files }: { files: DraftFile[] } = $props();
</script>

{#each files as file (file.id)}
  <div class="file">
    <Icon name={file.kind === "image" ? "image" : "draft"} /><span><b dir="auto">{file.name}</b>{fileSize(file.size)}</span>
  </div>
{/each}
