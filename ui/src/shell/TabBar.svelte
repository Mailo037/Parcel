<script lang="ts">
  import { folders, main, pages } from "$features";
  import { t } from "$lib/i18n";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  /** `covered` while an open mail lies over the bar. `away` while another bar has its place. */
  let { covered = false, away = false }: { covered?: boolean; away?: boolean } = $props();

  const tabs = [
    ...folders.filter((folder) => folder.tab).map((folder) => ({ ...folder, page: "mail", go: () => place.go(folder.id) })),
    ...pages.map((page) => ({ ...page, menu: undefined, page: page.id, go: () => (place.page = page.id) })),
  ];
  const active = (tab: (typeof tabs)[number]) => place.page === tab.page && (tab.page !== "mail" || place.folder === tab.id);

  let dock: HTMLElement;

  /** The bar measures its tabs, so that the mark can glide from one to the next at the width of its label. */
  function slide() {
    const on = dock.querySelector<HTMLElement>('button[data-on="true"]');
    if (!on?.offsetWidth) {
      dock.removeAttribute("data-lit");
      return;
    }
    dock.style.setProperty("--x", `${on.offsetLeft}px`);
    dock.style.setProperty("--w", `${on.offsetWidth}px`);
    if (!dock.hasAttribute("data-lit")) {
      void dock.offsetWidth;
      dock.setAttribute("data-lit", "");
    }
  }

  $effect(() => {
    const size = new ResizeObserver(slide);
    dock.querySelectorAll("button").forEach((button) => size.observe(button));
    return () => size.disconnect();
  });
  $effect(() => {
    void place.folder;
    void place.page;
    slide();
  });
</script>

<nav class="ptabs" data-away={away} aria-label={t("nav.main")} inert={covered}>
  <div class="dock" bind:this={dock}>
    <span class="pon" aria-hidden="true"></span>
    {#each tabs as tab (tab.id)}
      <button
        data-on={active(tab)}
        aria-current={active(tab) ? "page" : undefined}
        onclick={tab.go}
        {@attach tab.menu && holds(() => tab.menu!(place.account))}
      >
        <span class="tic"><Icon name={tab.icon} /></span><span>{t(tab.name)}</span>
      </button>
    {/each}
  </div>
  {#if main}<button class="fab" aria-label={t(main.name)} onclick={main.act}><Icon name={main.icon} /></button>{/if}
</nav>
