<script lang="ts">
  import type { Color, Stamp as Name } from "$lib/api";
  import { t, type Key } from "$lib/i18n";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { STAMP_NAMES } from "$lib/ui/stamps";

  /** `of` is the mailbox that the logo and the initials come from. */
  let { value = $bindable(), of }: { value: Name; of: { name: string; provider: string; color?: Color } } = $props();
</script>

<div class="stamps" role="radiogroup" aria-label={t("mailboxes.stamp")}>
  {#each STAMP_NAMES as stamp (stamp)}
    {const name = $derived(t(`mailboxes.stamp_${stamp}` as Key))}
    <button
      type="button"
      role="radio"
      aria-checked={stamp === value}
      data-on={stamp === value}
      aria-label={name}
      title={name}
      onclick={() => (value = stamp)}
    >
      <Stamp {stamp} {of} />
    </button>
  {/each}
</div>
