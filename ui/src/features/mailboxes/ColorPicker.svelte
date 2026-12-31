<script lang="ts">
  import type { Color } from "$lib/api";
  import { t, type Key } from "$lib/i18n";
  import Icon from "$lib/ui/Icon.svelte";
  import { COLORS } from "$lib/ui/stamps";

  /** The colour of a mailbox: its stamp, and the whole app while only its mail is shown. */
  let { value = $bindable() }: { value: Color } = $props();
</script>

<div class="colors" role="radiogroup" aria-label={t("mailboxes.color")}>
  {#each COLORS as color (color)}
    {const name = $derived(t(`mailboxes.color_${color}` as Key))}
    <button
      type="button"
      role="radio"
      aria-checked={color === value}
      data-on={color === value}
      data-tone={color}
      aria-label={name}
      title={name}
      onclick={() => (value = color)}
    >
      <Icon name="check" />
    </button>
  {/each}
</div>
