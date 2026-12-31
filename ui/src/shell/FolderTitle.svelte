<script lang="ts">
  import { folder, shownFolders } from "$features";
  import type { Folder } from "$lib/feature";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { place } from "$lib/state/place.svelte";
  import { drags, FLICK, give } from "$lib/ui/drag";
  import { lasts } from "$lib/ui/elastic";
  import Icon from "$lib/ui/Icon.svelte";
  import Turn from "$lib/ui/Turn.svelte";

  /**
   * The name of the folder on the phone. A tap opens the list of all folders. A finger that goes up or down turns the
   * names like a wheel, and the one in the middle opens when it lets go. After the last folder comes the first again.
   */
  let { open, bare, onclick }: { open: boolean; bare: boolean; onclick: () => void } = $props();

  /** One folder further for this many pixels. As high as a line of the wheel, so the name stays under the finger. */
  const STEP = 36;
  /** So much of the first step is enough. Above the title there is not much room for a finger. */
  const ENOUGH = 0.35;
  /** Where the wheel does not go on, it gives way by this part of a step. That is after one time around. */
  const OVER = 0.5;
  /** One quick swipe is one folder, however long it is. Whoever stays on it for longer goes on through all of them. */
  const QUICK = 280;
  const NEXT = 50;

  /**
   * The wheel is only there while it turns. `at` says which folder is in the middle, 1.5 is between the second and the
   * third, and `to` which one it would go to. Both go on below zero and beyond the last one.
   */
  let wheel = $state.raw<{ at: number; to: number; held: boolean } | null>(null);
  /** The folders on the wheel. They stay the same while it turns, although an empty one can lose its place in the list. */
  let names = $state.raw<Folder[]>([]);
  const around = (index: number) => names[((index % names.length) + names.length) % names.length];
  /** Below the name it already says what is in the folder that would open. */
  const current = $derived((wheel && around(wheel.to)) ?? folder(place.folder));
  const account = $derived(place.account ? mailboxes.get(place.account) : undefined);
  const status = $derived(current.status?.(place.account) ?? "");

  /** Where the finger took hold of it. */
  let from = $state.raw(0);
  let since = 0;
  let rests: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(rests));
  // Somebody went elsewhere before the wheel came to rest.
  $effect(() => {
    if (wheel && !wheel.held && around(wheel.to)?.id !== place.folder) wheel = null;
  });

  function turn(way: number) {
    const most = 1 + Math.max(0, performance.now() - since - QUICK) / NEXT;
    const to = from - way / STEP;
    const far = Math.min(names.length - 1, most);
    const inside = Math.max(from - far, Math.min(from + far, to));
    const gone = Math.abs(inside - from);
    const aimed = from + Math.sign(inside - from) * (gone < 1 ? Number(gone >= ENOUGH) : Math.round(gone));
    if (wheel?.held && wheel.to !== aimed) navigator.vibrate?.(8);
    wheel = { at: inside + give(to - inside, OVER), to: aimed, held: true };
  }

  const turns = drags({
    axis: "y",
    may() {
      clearTimeout(rests);
      names = shownFolders(place.account);
      from = names.findIndex(({ id }) => id === place.folder);
      since = performance.now();
      return names.length > 1;
    },
    move: turn,
    end(way, speed, lost) {
      if (!lost) turn(way);
      let to = lost ? from : (wheel?.to ?? from);
      // A flick goes one folder on, also when the finger did not come that far.
      if (to === from && Math.abs(speed) > FLICK) to = from - Math.sign(speed);
      wheel = { at: to, to, held: false };
      rests = setTimeout(() => (wheel = null), lasts("spring"));
      if (to !== from) place.go(around(to)!.id, "y", to > from ? 1 : -1);
    },
  });
</script>

{#snippet name(text: string)}{text}<Icon name="down" />{/snippet}

<button
  class="ptitle"
  aria-expanded={open}
  aria-label={t("nav.choose_folder")}
  data-wheel={wheel ? (wheel.held ? "turns" : "rests") : undefined}
  {onclick}
  {@attach turns}
>
  <h1>
    <Turn id={place.folder} way={() => (place.unseen || wheel ? null : { x: place.way })}>
      {@render name(t(folder(place.folder).name))}
    </Turn>
    {#if wheel}
      <span class="wheel" aria-hidden="true">
        <span style:transform="translateY({(from - names.length - wheel.at) * STEP}px)">
          {#each { length: names.length * 2 + 1 }, line (line)}
            {const index = $derived(from - names.length + line)}
            <span data-on={index === wheel.to}>{@render name(t(around(index)!.name))}</span>
          {/each}
        </span>
      </span>
    {/if}
  </h1>
  {#if !bare}<span>{account ? t("list.mailbox_status", { mailbox: account.name, status }) : status}</span>{/if}
</button>
