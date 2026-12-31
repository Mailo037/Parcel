<script lang="ts">
  import { fade } from "svelte/transition";
  import { fileSize, t } from "$lib/i18n";
  import { holds, menu, type MenuGroups } from "$lib/state/menu.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { viewer } from "$lib/state/viewer.svelte";
  import { preview } from "$lib/ui/preview";
  import { namer } from "./peek.svelte";
  import { fold } from "./motion";
  import { saveCopy, type Upload, type Uploads } from "./uploads.svelte";

  let { files }: { files: Uploads } = $props();

  /** Away from the keyboard too: whoever works with it goes on with the next file, or in the text. */
  function remove(file: Upload, from?: HTMLElement) {
    if (from) {
      const tile = from.closest(".file")!;
      const next = (tile.nextElementSibling ?? tile.previousElementSibling)?.querySelector<HTMLElement>(".fhit");
      (next ?? tile.closest(".cpage")?.querySelector("textarea"))?.focus();
    }
    void files.remove(file);
  }

  /** All of it is somewhere Parcel can read it: still on this device, or arrived in the engine. */
  const readable = (file: Upload) => file.source !== null || file.state === "done";
  const canView = (file: Upload) => file.sight !== null && readable(file);

  function show(file: Upload) {
    const sight = file.sight;
    if (!sight) return;
    void viewer.show({
      get name() {
        return file.name;
      },
      size: file.size,
      sight,
      load: () => file.content(),
      save: () => saveCopy(file),
    });
  }

  function groups(file: Upload, tile?: HTMLElement): MenuGroups {
    return [
      [
        ...(canView(file) ? [{ text: t("files.view"), icon: "show" as const, act: () => show(file) }] : []),
        ...(readable(file) ? [{ text: t("common.save"), icon: "download" as const, act: () => void saveCopy(file) }] : []),
        { text: t("compose.rename_file"), icon: "pen" as const, act: () => namer.show(files, file) },
        ...(file.state === "failed" ? [{ text: t("common.try_again"), icon: "refresh" as const, act: () => files.retry(file) }] : []),
      ],
      [{ text: t("common.remove"), icon: "x" as const, danger: true, act: () => remove(file, tile) }],
    ];
  }

  function open(event: MouseEvent & { currentTarget: HTMLElement }, file: Upload) {
    if (canView(file)) show(file);
    else menu.under(event.currentTarget, groups(file, event.currentTarget));
  }
</script>

{#if files.list.length > 0}
  <div class="cfiles" transition:fold>
    {#each files.list as file (file)}
      {const failed = $derived(file.state === "failed")}
      <div
        class="file"
        data-failed={failed}
        transition:fade={{ duration: 160 }}
        {@attach holds(
          () => groups(file),
          () => [file.name],
        )}
      >
        <i
          class="arrived"
          data-show={file.state === "loading"}
          role="progressbar"
          aria-label={t("compose.uploading", { name: file.name })}
          aria-valuenow={Math.round((100 * file.sent) / Math.max(1, file.size))}
          style:width="{(100 * file.sent) / Math.max(1, file.size)}%"
        ></i>
        <button
          class="fhit"
          aria-label={canView(file) ? t("files.view_name", { name: file.name }) : file.name}
          aria-haspopup={canView(file) ? "dialog" : "menu"}
          onclick={(event) => open(event, file)}
        ></button>
        {#if file.sight === "image"}
          <span class="fthumb">
            <Icon name="image" /><img alt="" draggable="false" {@attach preview(readable(file) ? () => file.content() : null)} />
          </span>
        {:else}
          <Icon name={file.kind === "image" ? "image" : "draft"} />
        {/if}
        <span title={file.name}><b><bdi>{file.name}</bdi></b>{failed ? t("compose.file_failed") : fileSize(file.size)}</span>
        {#if failed}
          <IconButton size="sm" icon="refresh" label={t("compose.retry_file", { name: file.name })} onclick={() => files.retry(file)} />
        {/if}
        <IconButton
          size="sm"
          icon="x"
          label={t("compose.remove_file", { name: file.name })}
          onclick={(event) => remove(file, event.detail === 0 ? event.currentTarget : undefined)}
        />
      </div>
    {/each}
  </div>
{/if}
