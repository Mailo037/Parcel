<script lang="ts">
  import { language, languages, setLanguage, t } from "$lib/i18n";
  import { chosenLanguage, match } from "$lib/i18n/language.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { findLanguages, nameIn } from "./languages";
  import { settingsSheet } from "./sheet.svelte";

  /** A short list needs no search. */
  const MANY = 8;

  let words = $state("");
  let list: HTMLElement | undefined = $state();
  const found = $derived(findLanguages(languages, words, language()));
  const system = $derived(languages.find((entry) => entry.code === match(navigator.languages))?.name ?? "");
  const close = () => (settingsSheet.languages = false);

  $effect(() => {
    if (settingsSheet.languages) words = "";
  });

  function choose(code: string | null) {
    close();
    void setLanguage(code).catch((error: unknown) => notices.fail(error));
  }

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

<Sheet open={settingsSheet.languages} label={t("settings.language")} look="langs" onclose={close}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="langbox" onkeydown={walk}>
    <header>
      <h2 tabindex="-1" data-autofocus={screen.phone || languages.length <= MANY || undefined}>{t("settings.language")}</h2>
      <IconButton icon="x" label={t("common.close")} onclick={close} />
    </header>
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
          data-autofocus={!screen.phone || undefined}
          onkeydown={(event) => {
            if (event.key !== "Enter" || !found[0]) return;
            // Otherwise the key also presses the button that opened this list and gets the keyboard back now.
            event.preventDefault();
            choose(found[0].code);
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
</Sheet>

{#snippet entry(code: string | null, name: string, other: string)}
  {const on = $derived(chosenLanguage() === code)}
  <button class="mi" role="radio" aria-checked={on} data-on={on} onclick={() => choose(code)}>
    <span>
      <b><bdi lang={code ?? undefined}>{name}</bdi></b>{#if other}<em><bdi>{other}</bdi></em>{/if}
    </span>
    {#if on}<Icon name="check" />{/if}
  </button>
{/snippet}
