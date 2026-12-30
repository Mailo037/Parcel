<script lang="ts">
  import { t } from "$lib/i18n";
  import IconButton from "$lib/ui/IconButton.svelte";
  import type { Letter } from "./letter.svelte";

  let { letter, look }: { letter: Letter; look: string } = $props();
  let input: HTMLInputElement;

  function take() {
    letter.files.add([...(input.files ?? [])]);
    // Otherwise the same file could not be chosen a second time.
    input.value = "";
  }
</script>

<IconButton {look} icon="clip" label={t("compose.attach")} onclick={() => input.click()} />
<input type="file" multiple hidden bind:this={input} onchange={take} />
