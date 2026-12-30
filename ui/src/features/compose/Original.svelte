<script lang="ts">
  import type { OriginalMail } from "$lib/api";
  import { t } from "$lib/i18n";
  import Icon from "$lib/ui/Icon.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import PlainText from "$features/inbox/PlainText.svelte";
  import { introOf } from "./intro";
  import type { Letter } from "./letter.svelte";

  let { letter, original }: { letter: Letter; original: OriginalMail } = $props();
  const id = $props.id();
  let unfolded = $state(false);
  const along = $derived(letter.intro !== undefined);

  function flip() {
    letter.intro = along ? undefined : introOf(original);
  }
</script>

<section class="orig" data-along={along}>
  <div>
    <button class="lnk" aria-expanded={unfolded} aria-controls={id} onclick={() => (unfolded = !unfolded)}>
      <Icon name="down" /><span>{along ? t("compose.original") : t("compose.original_out")}</span>
    </button>
    <button class="lnk" onclick={flip}>{along ? t("compose.leave_out") : t("compose.take_along")}</button>
  </div>
  <div class="unf" {id} data-open={unfolded}>
    <div>
      <div class="scroll quote" {@attach fadeEdges}><PlainText text="{letter.intro ?? introOf(original)}{'\n\n'}{original.text}" /></div>
    </div>
  </div>
</section>
