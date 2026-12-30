<script lang="ts">
  import type { Attachment } from "svelte/attachments";
  import { t } from "$lib/i18n";
  import { fadeEdges } from "$lib/ui/scroll";
  import FileTiles from "./FileTiles.svelte";
  import type { Letter } from "./letter.svelte";
  import Original from "./Original.svelte";

  let { letter }: { letter: Letter } = $props();

  /** An answer begins above the original, everything else goes on where it ended. */
  const cursor: Attachment<HTMLTextAreaElement> = (area) => {
    const at = letter.original ? 0 : area.value.length;
    area.setSelectionRange(...(letter.caret ?? [at, at]));
    const remember = () => {
      if (document.activeElement === area) letter.caret = [area.selectionStart, area.selectionEnd];
    };
    document.addEventListener("selectionchange", remember);
    return () => document.removeEventListener("selectionchange", remember);
  };
</script>

<textarea
  class="scroll"
  aria-label={t("compose.text")}
  placeholder={t("compose.text_hint")}
  data-autofocus
  dir={letter.text ? "auto" : undefined}
  bind:value={letter.text}
  {@attach cursor}
  {@attach fadeEdges}></textarea>
{#if letter.original}<Original {letter} original={letter.original} />{/if}
<FileTiles files={letter.files} />
