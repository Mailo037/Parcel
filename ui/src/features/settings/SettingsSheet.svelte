<script lang="ts">
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { marked } from "$lib/ui/marks.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Sheet from "$lib/ui/Sheet.svelte";
  import LanguageSheet from "./LanguageSheet.svelte";
  import SettingsBody from "./SettingsBody.svelte";
  import { settingsSheet } from "./sheet.svelte";

  const PARTS = [
    { id: "general", name: "settings.general" },
    { id: "mailboxes", name: "settings.mailboxes" },
  ] as const;

  let box: HTMLElement | undefined = $state();
  let page: HTMLElement | undefined = $state();
  /** More than one screenful. Then the parts are listed on the side. */
  let tall = $state(false);
  let current = $state<string>(PARTS[0].id);

  const close = () => (settingsSheet.open = false);
  const part = (id: string) => box?.querySelector<HTMLElement>(`[data-part="${id}"]`);

  $effect(() => {
    if (!box) return;
    const size = new ResizeObserver(() => (tall = box!.scrollHeight > box!.clientHeight + 1));
    size.observe(box);
    for (const child of box.children) size.observe(child);
    return () => size.disconnect();
  });
  $effect(() => {
    if (settingsSheet.open && screen.phone) return layers.push(close, page, true);
  });

  /** Marks the part that is on top. At the very end it is the last one, however short it is. */
  function follow() {
    if (!box) return;
    const end = box.scrollTop + box.clientHeight >= box.scrollHeight - 2;
    current = (end ? PARTS.at(-1) : PARTS.findLast(({ id }) => part(id)!.offsetTop <= box!.scrollTop + 48))?.id ?? PARTS[0].id;
  }

  function show(id: string) {
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
    box?.scrollTo({ top: part(id)!.offsetTop, behavior: calm ? "auto" : "smooth" });
  }
</script>

{#if screen.phone}
  <section class="pg pset" bind:this={page} aria-label={t("settings.title")} data-open={settingsSheet.open} inert={!settingsSheet.open}>
    <header class="phd slim">
      <IconButton look="pib" icon="back" label={t("common.back")} onclick={close} />
      <h1>{t("settings.title")}</h1>
    </header>
    <main class="sheetbox"><div class="scroll setbody" {@attach fadeEdges}><SettingsBody /></div></main>
  </section>
{:else}
  <Sheet open={settingsSheet.open} label={t("settings.title")} look={tall ? "settings tall" : "settings"} lowest onclose={close}>
    <header>
      <h2 tabindex="-1" data-autofocus>{t("settings.title")}</h2>
      <IconButton icon="x" label={t("common.close")} onclick={close} />
    </header>
    <div class="setcols">
      {#if tall}
        <nav aria-label={t("settings.title")} {@attach marked(() => current)}>
          <span class="spot" aria-hidden="true"></span>
          {#each PARTS as { id, name } (id)}
            <button class="mi" data-on={current === id} aria-current={current === id || undefined} onclick={() => show(id)}>
              <span>{t(name)}</span>
            </button>
          {/each}
        </nav>
      {/if}
      <div class="scroll setbody" bind:this={box} onscroll={follow} {@attach fadeEdges}><SettingsBody /></div>
    </div>
  </Sheet>
{/if}
<LanguageSheet />
