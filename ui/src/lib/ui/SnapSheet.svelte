<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { feel } from "$lib/feel";

  interface Props {
    /** Stands on the head and goes away first. Every element in it is a step of its own. */
    above: Snippet;
    children: Snippet;
    /** `main` when this sheet is what the page is about. */
    role?: "main";
    /** The box that scrolls, for whoever has to move it. */
    box?: HTMLElement | undefined;
    /** So many elements above the sheet are out of sight. */
    gone?: number;
  }
  let { above, children, role, box = $bindable(), gone = $bindable(0) }: Props = $props();

  const REACH = 28;
  let head: HTMLElement;
  let sheet: HTMLElement;
  /** Further down than the beginning of the sheet. */
  let deep = $state(false);

  const follow: Attachment<HTMLElement> = (el) => {
    /** A finger moves the page, or it still glides and snaps after one. Only then does a step tick, not when the page moves by itself. */
    let hand = false;
    let scrolled = false;
    let height = 0;
    let whole = true;
    /**
     * What unfolds above the sheet unfolds in sight. The browser would hold on to the sheet and leave it above the edge.
     * Somebody who writes in the sheet needs the room more.
     */
    const hold = () => {
      if (whole && head.offsetHeight !== height && !sheet.contains(document.activeElement)) el.scrollTop = 0;
      height = head.offsetHeight;
      whole = el.scrollTop < 1;
    };
    const update = () => {
      hold();
      const past = el.scrollTop - sheet.offsetTop;
      sheet.style.setProperty("--ft", `${Math.min(REACH, Math.max(0, past))}px`);
      sheet.style.setProperty("--fb", `${Math.min(REACH, Math.max(0, el.scrollHeight - el.clientHeight - el.scrollTop))}px`);
      const steps = [...head.children].filter((step) => (step as HTMLElement).offsetTop + step.clientHeight <= el.scrollTop + 1).length;
      // Every step of the head, and the sheet arriving at the top, is a notch under the finger.
      if (hand && (steps !== gone || past > 1 !== deep)) feel("tick");
      deep = past > 1;
      gone = steps;
    };
    const scroll = () => {
      scrolled = true;
      update();
    };
    const touch = () => {
      hand = true;
      scrolled = false;
    };
    // A tap that moved nothing leaves no hand behind.
    const lift = () => {
      if (!scrolled) hand = false;
    };
    const rest = () => (hand = false);
    el.addEventListener("scroll", scroll, { passive: true });
    el.addEventListener("touchstart", touch, { passive: true });
    el.addEventListener("touchend", lift, { passive: true });
    el.addEventListener("scrollend", rest);
    const size = new ResizeObserver(update);
    for (const part of [el, head, sheet]) size.observe(part);
    return () => {
      el.removeEventListener("scroll", scroll);
      el.removeEventListener("touchstart", touch);
      el.removeEventListener("touchend", lift);
      el.removeEventListener("scrollend", rest);
      size.disconnect();
    };
  };
</script>

<!-- The light sheet of a phone page. Swiping up first puts away what stands above it, then the sheet scrolls. -->
<div class="snaps" bind:this={box} data-deep={deep} {@attach follow}>
  <div class="above" bind:this={head}>{@render above()}</div>
  <div class="sheetbox" {role} bind:this={sheet}>{@render children()}</div>
</div>
