<script lang="ts">
  import { settingsPages } from "$features";
  import type { SettingsPage } from "$lib/feature";
  import { t } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import { settings, type InnerPage } from "$lib/state/settings.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { comes, leaves, type Way } from "$lib/ui/elastic";
  import { marked } from "$lib/ui/marks.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { findSettings, shine, type Hit } from "./find";
  import PhonePage from "./PhonePage.svelte";

  const pages = $derived(settingsPages.filter((page) => !page.hidden?.()));
  const page = $derived(pages.find(({ id }) => id === settings.page));
  /** The desktop always shows one of them. */
  const current = $derived(page ?? pages[0]!);

  /** The pages stand below each other in the list, and an inner page lies behind its page. A new visit just begins. */
  let last = { visit: 0, page: "", inner: false };
  let from: Way | null = null;
  function way(): Way | null {
    const now = { visit: settings.visit, page: current.id, inner: settings.inner !== null };
    const place = (id: string) => pages.findIndex((entry) => entry.id === id);
    if (now.visit !== last.visit) from = null;
    else if (now.page !== last.page) from = { y: Math.sign(place(now.page) - place(last.page)) };
    else if (now.inner !== last.inner) from = { x: now.inner ? 1 : -1 };
    last = now;
    return from;
  }

  /** What slides out on the phone keeps its content until it is out of sight. */
  function kept<T>(read: () => T | null | undefined): () => T | undefined {
    let last: T | undefined;
    const value = $derived((last = read() ?? last));
    return () => value;
  }
  const lastPage = kept<SettingsPage>(() => page);
  const lastInner = kept<InnerPage>(() => settings.inner);

  /** The search in the list of pages. While something is typed, the list shows what fits instead of the pages. */
  let words = $state("");
  /** The hit that Enter opens. The arrow keys walk through them. */
  let chosen = $state(0);
  const hits = $derived(words.trim() ? findSettings(pages, words, (entry) => t(entry.name)) : null);
  /** What lights up once its page is there. */
  let glow: string | null = null;
  /** The page on screen, where a hit on the same page lights up at once. */
  let shown: HTMLElement | undefined;

  // Every visit begins with an empty search.
  $effect(() => {
    void settings.visit;
    words = "";
  });

  function go(hit: Hit) {
    words = "";
    if (hit.page.id === current.id && !settings.inner) {
      if (hit.text && shown) shine(shown, hit.text);
      return;
    }
    glow = hit.text ?? null;
    settings.show(hit.page.id);
  }

  function seek(event: KeyboardEvent) {
    const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
    if (step && hits?.length) {
      event.preventDefault();
      chosen = Math.max(0, Math.min(hits.length - 1, chosen + step));
    } else if (event.key === "Enter" && hits?.[chosen]) {
      event.preventDefault();
      go(hits[chosen]!);
    } else if (event.key === "Escape" && words) {
      // Escape first empties the search, and only then closes the settings.
      event.preventDefault();
      words = "";
    }
  }

  /** A page that a hit opened lights up what was found on it. */
  function lights(body: HTMLElement) {
    shown = body;
    const text = glow;
    glow = null;
    if (text) requestAnimationFrame(() => shine(body, text));
  }

  let title: HTMLElement | undefined = $state();
  /** The button with the keyboard can be gone together with its page. Then the title takes over. */
  $effect(() => {
    void settings.inner;
    const lost = document.activeElement === document.body || document.activeElement?.closest(".setbody[inert]");
    if (settings.open && !screen.phone && lost) title?.focus();
  });
</script>

{#snippet body(shown: SettingsPage | InnerPage, way: () => Way | null)}
  {const own = $derived("own" in shown && shown.own)}
  <div
    class={["setbody", own ? "own" : "scroll"]}
    out:leaves={{ way }}
    {@attach comes(way, { parts: ":scope > *", far: 40 })}
    {@attach own ? undefined : fadeEdges}
    {@attach lights}
  >
    <shown.Body />
  </div>
{/snippet}

{#if screen.phone}
  <PhonePage open={settings.open && settings.entry === 0} covered={settings.page !== null} name={t("settings.title")}>
    <div class="scroll setbody setlist" {@attach fadeEdges}>
      {#each pages as entry (entry.id)}
        <button class="boxrow" onclick={() => settings.show(entry.id)}>
          <span class="pst"><Icon name={entry.icon} /></span>
          <span>
            <b>{t(entry.name)}</b>{#if entry.value?.()}<em>{entry.value()}</em>{/if}
          </span>
          <Icon name="right" />
        </button>
      {/each}
    </div>
  </PhonePage>
  <PhonePage
    open={settings.open && settings.entry <= 1 && settings.page !== null}
    covered={settings.inner !== null}
    name={lastPage() ? t(lastPage()!.name) : ""}
  >
    {#if lastPage()}{#key settings.visit}{@render body(lastPage()!, () => null)}{/key}{/if}
  </PhonePage>
  <PhonePage open={settings.open && settings.inner !== null} name={lastInner() ? t(lastInner()!.name) : ""}>
    {#if lastInner()}{#key settings.visit}{@render body(lastInner()!, () => null)}{/key}{/if}
  </PhonePage>
{:else}
  <Sheet open={settings.open} label={t("settings.title")} look="settings" onclose={() => settings.close()}>
    <nav class="scroll" aria-label={t("settings.title")} {@attach marked(() => (hits ? chosen : current.id))} {@attach fadeEdges}>
      <span class="spot" aria-hidden="true"></span>
      <h2>{t("settings.title")}</h2>
      <label class="seek setseek">
        <Icon name="search" />
        <input
          bind:value={words}
          placeholder={t("settings.search")}
          aria-label={t("settings.search")}
          autocomplete="off"
          spellcheck="false"
          enterkeyhint="search"
          oninput={() => (chosen = 0)}
          onkeydown={seek}
        />
      </label>
      {#if hits}
        {#each hits as hit, at (`${hit.page.id} ${hit.text ?? ""}`)}
          <button class="mi hit" data-on={at === chosen} onclick={() => go(hit)}>
            <Icon name={hit.page.icon} />
            <span>
              <b>{hit.text ?? t(hit.page.name)}</b>{#if hit.text}<em>{t(hit.page.name)}</em>{/if}
            </span>
          </button>
        {:else}
          <p class="setnone" role="status">{t("settings.search_none")}</p>
        {/each}
      {:else}
        {#each pages as entry (entry.id)}
          {const on = $derived(entry.id === current.id)}
          <button class="mi" data-on={on} aria-current={on ? "page" : undefined} onclick={() => settings.show(entry.id)}>
            <Icon name={entry.icon} /><span>{t(entry.name)}</span>
          </button>
        {/each}
      {/if}
    </nav>
    <div class="setpage">
      <header>
        {#if settings.inner}
          <IconButton icon="back" label={t("common.back")} onclick={() => settings.show(settings.page)} />
        {/if}
        <h2 bind:this={title} tabindex="-1" data-autofocus>{t((settings.inner ?? current).name)}</h2>
        <IconButton icon="x" label={t("common.close")} onclick={() => settings.close()} />
      </header>
      <div class="turns">
        {#key `${settings.visit} ${settings.inner ? "inner" : current.id}`}{@render body(settings.inner ?? current, way)}{/key}
      </div>
    </div>
  </Sheet>
{/if}
