<script lang="ts">
  import { tick } from "svelte";
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import Field from "$lib/ui/Field.svelte";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { namer } from "./peek.svelte";
  import { cleanName } from "./uploads.svelte";

  let input: HTMLInputElement | undefined = $state();

  // The name is marked without its ending, so that typing keeps the kind of file.
  $effect(() => {
    if (!namer.open || !input || !namer.fresh) return;
    namer.fresh = false;
    const field = input;
    void tick().then(() => {
      const dot = field.value.lastIndexOf(".");
      field.setSelectionRange(0, dot > 0 ? dot : field.value.length);
    });
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (cleanName(namer.name)) namer.save();
  }
</script>

<Sheet open={namer.open} label={t("compose.rename_file")} look="ask fname" onclose={() => namer.close()}>
  <form novalidate onsubmit={submit}>
    <h2>{t("compose.rename_file")}</h2>
    <Field label={t("compose.file_name")} bind:value={namer.name} bind:input data-autofocus autocomplete="off" spellcheck="false" />
    <footer class="acts">
      <span class="gap"></span>
      <Button onclick={() => namer.close()}>{t("common.cancel")}</Button>
      <Button kind="main" type="submit" disabled={!cleanName(namer.name)}>{t("common.save")}</Button>
    </footer>
  </form>
</Sheet>
