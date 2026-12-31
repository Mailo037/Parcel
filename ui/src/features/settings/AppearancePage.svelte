<script lang="ts">
  import type { Snippet } from "svelte";
  import { canFeel } from "$lib/feel";
  import { t } from "$lib/i18n";
  import { prefs, setPrefs, type Density, type Theme } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import SettingsPart from "$lib/ui/SettingsPart.svelte";
  import Toggle from "$lib/ui/Toggle.svelte";
  import Picture from "./Picture.svelte";
  import { THEMES, VIEWS } from "./looks";

  /** On the desktop Compact also folds the sidebar, the same as the button above the list. */
  const useDensity = (density: Density) => setPrefs(screen.phone ? { density } : { density, sidebar: density === "spacious" });
</script>

<SettingsPart name={t("settings.theme")}>
  {@render tiles(t("settings.theme"), THEMES, prefs.theme, (theme: Theme) => setPrefs({ theme }), themed)}
</SettingsPart>
<SettingsPart name={t("view.name")}>
  {@render tiles(t("view.name"), VIEWS, prefs.density, useDensity, dense)}
</SettingsPart>
<SettingsPart name={t("settings.colors")}>
  <Toggle on={prefs.colors} label={t("settings.colors_on")} onchange={(colors) => setPrefs({ colors })} />
</SettingsPart>
{#if canFeel()}
  <SettingsPart name={t("settings.feel")}>
    <Toggle on={prefs.feel} label={t("settings.feel_on")} onchange={(feel) => setPrefs({ feel })} />
  </SettingsPart>
{/if}

{#snippet themed(theme: Theme)}
  {#if theme === "system"}
    <Picture theme="light" density={prefs.density} /><Picture theme="dark" density={prefs.density} />
  {:else}
    <Picture {theme} density={prefs.density} />
  {/if}
{/snippet}
{#snippet dense(density: Density)}<Picture theme={screen.theme} {density} />{/snippet}

{#snippet tiles<T extends string>(
  label: string,
  all: typeof THEMES | typeof VIEWS,
  value: T,
  choose: (id: T) => void,
  picture: Snippet<[T]>,
)}
  <div class="tiles" role="radiogroup" aria-label={label}>
    {#each all as { id, name } (id)}
      {const on = $derived(id === value)}
      <button role="radio" aria-checked={on} data-on={on} onclick={() => choose(id as T)}>
        <span class="shot">
          {@render picture(id as T)}{#if on}<Icon name="check" />{/if}
        </span>
        <b>{t(name)}</b>
      </button>
    {/each}
  </div>
{/snippet}
