<script lang="ts">
  import { settingsPages } from "$features";
  import type { SettingsPage } from "$lib/feature";
  import { t } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import { settings, type InnerPage } from "$lib/state/settings.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Sheet from "$lib/ui/Sheet.svelte";
  import PhonePage from "./PhonePage.svelte";

  const pages = $derived(settingsPages.filter((page) => !page.hidden?.()));
  const page = $derived(pages.find(({ id }) => id === settings.page));

  /** What slides out on the phone keeps its content until it is out of sight. */
  function kept<T>(read: () => T | null | undefined): () => T | undefined {
    let last: T | undefined;
    const value = $derived((last = read() ?? last));
    return () => value;
  }
  const lastPage = kept<SettingsPage>(() => page);
  const lastInner = kept<InnerPage>(() => settings.inner);

  let title: HTMLElement | undefined = $state();
  /** The button with the keyboard can be gone together with its page. Then the title takes over. */
  $effect(() => {
    void settings.inner;
    if (settings.open && !screen.phone && document.activeElement === document.body) title?.focus();
  });
</script>

{#snippet body(shown: SettingsPage | InnerPage)}
  {#key settings.visit}
    <div class={["setbody", "own" in shown && shown.own ? "own" : "scroll"]} {@attach "own" in shown && shown.own ? undefined : fadeEdges}>
      <shown.Body />
    </div>
  {/key}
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
    {#if lastPage()}{@render body(lastPage()!)}{/if}
  </PhonePage>
  <PhonePage open={settings.open && settings.inner !== null} name={lastInner() ? t(lastInner()!.name) : ""}>
    {#if lastInner()}{@render body(lastInner()!)}{/if}
  </PhonePage>
{:else}
  {const current = $derived(page ?? pages[0]!)}
  <Sheet open={settings.open} label={t("settings.title")} look="settings" onclose={() => settings.close()}>
    <nav class="scroll" aria-label={t("settings.title")} {@attach fadeEdges}>
      <h2>{t("settings.title")}</h2>
      {#each pages as entry (entry.id)}
        {const on = $derived(entry.id === current.id)}
        <button class="mi" data-on={on} aria-current={on ? "page" : undefined} onclick={() => settings.show(entry.id)}>
          <Icon name={entry.icon} /><span>{t(entry.name)}</span>
        </button>
      {/each}
    </nav>
    <div class="setpage">
      <header>
        {#if settings.inner}
          <IconButton icon="back" label={t("common.back")} onclick={() => settings.show(settings.page)} />
        {/if}
        <h2 bind:this={title} tabindex="-1" data-autofocus>{t((settings.inner ?? current).name)}</h2>
        <IconButton icon="x" label={t("common.close")} onclick={() => settings.close()} />
      </header>
      {#key settings.inner ?? current}{@render body(settings.inner ?? current)}{/key}
    </div>
  </Sheet>
{/if}
