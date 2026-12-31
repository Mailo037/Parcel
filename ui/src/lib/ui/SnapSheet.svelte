<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";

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
    const update = () => {
      const past = el.scrollTop - sheet.offsetTop;
      sheet.style.setProperty("--ft", `${Math.min(REACH, Math.max(0, past))}px`);
      sheet.style.setProperty("--fb", `${Math.min(REACH, Math.max(0, el.scrollHeight - el.clientHeight - el.scrollTop))}px`);
      deep = past > 1;
      gone = [...head.children].filter((step) => (step as HTMLElement).offsetTop + step.clientHeight <= el.scrollTop + 1).length;
    };
    el.addEventListener("scroll", update, { passive: true });
    const size = new ResizeObserver(update);
    for (const part of [el, head, sheet]) size.observe(part);
    return () => {
      el.removeEventListener("scroll", update);
      size.disconnect();
    };
  };
</script>

<!-- The light sheet of a phone page. Swiping up first puts away what stands above it, then the sheet scrolls. -->
<div class="snaps" bind:this={box} data-deep={deep} {@attach follow}>
  <div class="above" bind:this={head}>{@render above()}</div>
  <div class="sheetbox" {role} bind:this={sheet}>{@render children()}</div>
</div>
