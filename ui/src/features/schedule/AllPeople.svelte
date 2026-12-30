<script lang="ts">
  import { t } from "$lib/i18n";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    /** How many people get the mail. */
    n: number;
    open: boolean;
    onclick: (open: boolean) => void;
  }
  let { n, open, onclick }: Props = $props();
</script>

<!-- A mail to many people would otherwise fill the whole page with their names. -->
<button class="everybody" aria-expanded={open} onclick={() => onclick(!open)}>
  <Icon name="down" />{open ? t("schedule.few_people") : t("schedule.all_people", { n })}
</button>
