<script lang="ts">
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { desk } from "./desk.svelte";
  import type { Letter } from "./letter.svelte";

  let { letter }: { letter: Letter } = $props();
  const later = $derived(letter.at !== null);
</script>

<Button kind="main" waiting={letter.sending} onclick={() => desk.send()}>
  <span class="either">
    <span data-show={!later}><Icon name="send" />{t("compose.send")}</span>
    <span data-show={later}><Icon name="planned" />{t("compose.schedule")}</span>
  </span>
</Button>
