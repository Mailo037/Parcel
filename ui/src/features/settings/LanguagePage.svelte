<script lang="ts">
  import { language, languages, setLanguage, t } from "$lib/i18n";
  import { chosenLanguage, match } from "$lib/i18n/language.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import { addFlagFont, findLanguages, flagOf, nameIn } from "./languages";

  /** A short list needs no search. */
  const MANY = 8;

  let words = $state("");
  let list: HTMLElement | undefined = $state();
  const found = $derived(findLanguages(languages, words, language()));
  const system = $derived(languages.find((entry) => entry.code === match(navigator.languages))?.name ?? "");

  void addFlagFont();

  const choose = (code: string | null) => void setLanguage(code).catch((error: unknown) => notices.fail(error));

  /** The arrow keys walk through the list, also from the search field. */
  function walk(event: KeyboardEvent) {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (!step || !list) return;
    event.preventDefault();
    const items = [...list.querySelectorAll<HTMLElement>("button")];
    const at = items.indexOf(document.activeElement as HTMLElement);
    items[Math.max(0, Math.min(items.length - 1, at + step))]?.focus();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="langbox" onkeydown={walk}>
  {#if languages.length > MANY}
    <label class="seek">
      <Icon name="search" />
      <input
        bind:value={words}
        placeholder={t("settings.language_search")}
        aria-label={t("settings.language_search")}
        autocomplete="off"
        spellcheck="false"
        enterkeyhint="search"
        onkeydown={(event) => {
          if (event.key === "Enter" && words.trim() && found[0]) choose(found[0].code);
        }}
      />
    </label>
  {/if}
  <div class="scroll" role="radiogroup" aria-label={t("settings.language")} bind:this={list} {@attach fadeEdges}>
    {#if !words.trim()}
      {@render entry(null, t("settings.language_system"), system)}
    {/if}
    {#each found as { code, name } (code)}
      {const local = $derived(nameIn(code, language()))}
      {@render entry(code, name, local.toLocaleLowerCase() === name.toLocaleLowerCase() ? "" : local)}
    {:else}
      <p class="empty">{t("settings.language_none")}</p>
    {/each}
  </div>
</div>

{#snippet entry(code: string | null, name: string, other: string)}
  {const on = $derived(chosenLanguage() === code)}
  <button class="mi" role="radio" aria-checked={on} data-on={on} onclick={() => choose(code)}>
    <span class="flag" aria-hidden="true">{code ? flagOf(code) : ""}</span>
    <b><bdi lang={code ?? undefined}>{name}</bdi></b>
    {#if other}<em><bdi>{other}</bdi></em>{/if}
    {#if on}<Icon name="check" />{/if}
  </button>
{/snippet}
