<script lang="ts">
  import { tick } from "svelte";
  import { folders, main, pages } from "$features";
  import { feel } from "$lib/feel";
  import { direction, t } from "$lib/i18n";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { drags, FLICK, give } from "$lib/ui/drag";
  import Icon from "$lib/ui/Icon.svelte";
  import { type Going, puts } from "$lib/ui/marks.svelte";
  import { stir } from "$lib/ui/motion/live";

  interface Props {
    /** An open mail lies over the bar. */
    covered?: boolean;
    /** Another bar has its place. */
    away?: boolean;
    /** Somebody tapped the tab of the list that is on screen already. */
    onagain: () => void;
  }
  let { covered = false, away = false, onagain }: Props = $props();

  const tabs = [
    ...folders.filter((folder) => folder.tab).map((folder) => ({ ...folder, page: "mail", go: () => place.go(folder.id) })),
    ...pages.map((page) => ({ ...page, menu: undefined, page: page.id, go: () => (place.page = page.id) })),
  ];
  const active = (tab: (typeof tabs)[number]) => place.page === tab.page && (tab.page !== "mail" || place.folder === tab.id);

  let dock: HTMLElement;
  let mark: HTMLElement;
  /** The tab that a finger holds the mark over. It opens when the finger lets go. */
  let aimed = $state<number | null>(null);
  const lit = (tab: (typeof tabs)[number], index: number) => (aimed === null ? active(tab) : aimed === index);

  /** The bar measures its tabs, so that the mark can glide from one to the next at the width of its label. */
  function slide(how: Going = "swings") {
    if (aimed !== null) return;
    const on = dock.querySelectorAll("button")[tabs.findIndex(active)];
    if (!on?.offsetWidth) {
      dock.removeAttribute("data-lit");
      return;
    }
    // From nowhere there is no way to show.
    put(on.offsetLeft, on.offsetWidth, dock.hasAttribute("data-lit") ? how : "jumps");
    dock.setAttribute("data-lit", "");
  }

  /** The mark is as high as the bar, only its left and right edge move. */
  function put(x: number, width: number, how: Going) {
    const all = [...dock.querySelectorAll("button")].map((tab) => [tab.offsetLeft, tab.offsetLeft + tab.offsetWidth] as const);
    const walls = { left: Math.min(...all.map(([left]) => left)), right: Math.max(...all.map(([, right]) => right)), top: 0, bottom: 0 };
    puts(mark, { left: x, right: x + width, top: 0, bottom: 0 }, how, walls);
  }

  /** At the ends the mark gives way by this much, and gets narrower. */
  const SQUEEZE = 20;
  /** A mark that is not below the finger needs this long to get there. */
  const CATCH = 160;
  let spots: { index: number; x: number; width: number; mid: number }[] = [];
  let mid = 0;
  let caught: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(caught));

  /** Takes the mark along. Between two tabs it is as wide as the way from one to the other says. */
  function carry(to: number) {
    const [first, last] = [spots[0]!, spots.at(-1)!];
    const at = Math.max(first.mid, Math.min(last.mid, to));
    const next = Math.max(
      1,
      spots.findIndex((spot) => at <= spot.mid),
    );
    const [a, b] = [spots[next - 1]!, spots[next]!];
    const part = (at - a.mid) / (b.mid - a.mid);
    const width = a.width + (b.width - a.width) * part;
    const over = give(to - at, SQUEEZE);
    put(at - width / 2 + Math.max(0, over), width - Math.abs(over), dock.dataset.drag === "catch" ? "follows" : "jumps");
    const now = (part < 0.5 ? a : b).index;
    if (aimed !== null && aimed !== now) {
      feel("tick");
      stir(dock.querySelectorAll("button")[now]);
    }
    aimed = now;
  }

  const drag = drags({
    axis: "x",
    may(_, first) {
      const all = [...dock.querySelectorAll("button")];
      // From the left, so in a language that is read from the right the last tab is the first here.
      spots = all
        .map((tab, index) => ({ index, x: tab.offsetLeft, width: tab.offsetWidth, mid: tab.offsetLeft + tab.offsetWidth / 2 }))
        .sort((a, b) => a.x - b.x);
      const finger = first.clientX - dock.getBoundingClientRect().left;
      const on = spots.find(({ index }) => active(tabs[index]!));
      const below = on !== undefined && finger >= on.x && finger <= on.x + on.width;
      // Below the finger the mark moves on from where it is, otherwise it comes to the finger.
      mid = below ? on.mid : finger;
      dock.dataset.drag = below ? "on" : "catch";
      if (!below) caught = setTimeout(() => (dock.dataset.drag = "on"), CATCH);
      dock.setAttribute("data-lit", "");
      return spots.length > 1;
    },
    move: (way) => carry(mid + way),
    end(way, speed, lost) {
      if (!lost) carry(mid + way);
      const from = spots.findIndex(({ index }) => active(tabs[index]!));
      let to = lost ? from : spots.findIndex(({ index }) => index === aimed);
      // A flick goes on to the next tab, also when the mark has not come that far.
      if (to === from && Math.abs(speed) > FLICK) to = Math.max(0, Math.min(spots.length - 1, to + Math.sign(speed)));
      clearTimeout(caught);
      delete dock.dataset.drag;
      aimed = null;
      const spot = spots[to];
      if (spot && to !== from) tabs[spot.index]!.go();
      slide();
    },
  });

  $effect(() => {
    const size = new ResizeObserver(() => slide("jumps"));
    dock.querySelectorAll("button").forEach((button) => size.observe(button));
    return () => size.disconnect();
  });
  $effect(() => {
    void place.folder;
    void place.page;
    slide();
  });
  // Another language can turn the bar around, and no size changes with that.
  $effect(() => {
    void direction();
    void tick().then(() => {
      dock?.removeAttribute("data-lit");
      if (dock) slide();
    });
  });
</script>

<nav class="ptabs" data-away={away} aria-label={t("nav.main")} inert={covered}>
  <div class="dock" bind:this={dock} {@attach drag}>
    <span class="pon" aria-hidden="true" bind:this={mark}></span>
    {#each tabs as tab, index (tab.id)}
      <button
        data-on={lit(tab, index)}
        aria-current={active(tab) ? "page" : undefined}
        onclick={() => (active(tab) && tab.page === "mail" ? onagain() : tab.go())}
        {@attach tab.menu && holds(() => tab.menu!(place.account))}
      >
        <span class="tic"><Icon name={tab.icon} /></span><span>{t(tab.name)}</span>
      </button>
    {/each}
  </div>
  {#if main}<button class="fab" aria-label={t(main.name)} onclick={main.act}><Icon name={main.icon} /></button>{/if}
</nav>
