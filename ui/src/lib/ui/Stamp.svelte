<script lang="ts">
  import type { Color, Stamp } from "$lib/api/types.gen";
  import { initials } from "$lib/text";
  import LogoMark from "./LogoMark.svelte";
  import { LOGOS } from "./logos";
  import { PAPER, STAMPS, tone as toneOf } from "./stamps";

  /**
   * The stamp of a mailbox. `logo` and `letter` draw from the mailbox itself, so they need `of`.
   * Without it they show the letter of nobody, a question mark. The colour of `of` paints the paper.
   */
  let { stamp, of }: { stamp: Stamp; of?: { name: string; provider: string; color?: Color } | undefined } = $props();
  const tone = $derived(toneOf({ stamp, color: of?.color }));
  const logo = $derived(stamp === "logo" && of ? LOGOS[of.provider] : undefined);
  const layers = $derived(stamp === "logo" || stamp === "letter" ? undefined : STAMPS[stamp]);
  const letters = $derived(initials(of?.name ?? ""));
</script>

{#if logo}
  <svg class="stamp logo" viewBox="0 0 40 48" data-tone={tone} aria-hidden="true">
    <path class="sb" d={PAPER} />
    <LogoMark {logo} />
  </svg>
{:else if layers}
  <svg class="stamp" viewBox="0 0 40 48" data-tone={tone} data-picture={stamp} aria-hidden="true">
    <path class="sb" d={PAPER} />
    <path class="s1" d={layers[0]} />
    <path class="s2" d={layers[1]} />
    <path class="s3" d={layers[2]} />
  </svg>
{:else}
  <svg class="stamp letters" viewBox="0 0 40 48" data-tone={tone} aria-hidden="true">
    <path class="sb" d={PAPER} />
    <text x="20" y="25" data-long={letters.length > 1}>{letters}</text>
  </svg>
{/if}
