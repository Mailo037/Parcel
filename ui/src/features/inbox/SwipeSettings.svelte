<script lang="ts">
  import { t } from "$lib/i18n";
  import { menu } from "$lib/state/menu.svelte";
  import { prefs, setPrefs, SWIPES, type SwipeChoice } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import SettingRow from "$lib/ui/SettingRow.svelte";
  import { swipeChoice } from "./swipes";

  const sides = $derived([
    { side: "swipeRight" as const, label: t("swipe.right") },
    { side: "swipeLeft" as const, label: t("swipe.left") },
  ]);
  const choose = (button: HTMLElement, side: "swipeRight" | "swipeLeft") => {
    const item = (choice: SwipeChoice) => ({
      ...swipeChoice(choice),
      chosen: prefs[side] === choice,
      act: () => setPrefs({ [side]: choice }),
    });
    menu.under(button, [SWIPES.map(item)]);
  };
</script>

{#if screen.phone}
  {#each sides as { side, label } (side)}
    {const now = $derived(swipeChoice(prefs[side]))}
    <SettingRow {label}>
      <button class="btn" aria-haspopup="menu" aria-label="{label}: {now.text}" onclick={(event) => choose(event.currentTarget, side)}>
        <Icon name={now.icon} /><span>{now.text}</span><Icon name="down" />
      </button>
    </SettingRow>
  {/each}
{/if}
