<script lang="ts">
  import { t } from "$lib/i18n";
  import { menu } from "$lib/state/menu.svelte";
  import { prefs, setPrefs } from "$lib/state/prefs.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import SettingRow from "$lib/ui/SettingRow.svelte";
  import { swipeChoice, swipeChoices } from "./swipes";

  const sides = $derived([
    { side: "swipeRight" as const, label: t("swipe.right") },
    { side: "swipeLeft" as const, label: t("swipe.left") },
  ]);
  const choose = (button: HTMLElement, side: "swipeRight" | "swipeLeft") => {
    const now = swipeChoice(prefs[side]).id;
    const items = swipeChoices().map(({ id, ...choice }) => ({ ...choice, chosen: id === now, act: () => setPrefs({ [side]: id }) }));
    menu.under(button, [items]);
  };
</script>

<div class="setpart">
  {#each sides as { side, label } (side)}
    {const now = $derived(swipeChoice(prefs[side]))}
    <SettingRow {label}>
      <button class="btn" aria-haspopup="menu" aria-label="{label}: {now.text}" onclick={(event) => choose(event.currentTarget, side)}>
        <Icon name={now.icon} /><span>{now.text}</span><Icon name="down" />
      </button>
    </SettingRow>
  {/each}
</div>
