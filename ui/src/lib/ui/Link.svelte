<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAnchorAttributes } from "svelte/elements";
  import { host } from "$lib/api";
  import { notices } from "$lib/state/notices.svelte";

  interface Props extends HTMLAnchorAttributes {
    href: string;
    children: Snippet;
  }
  /** A web page or a mail address. Parcel stays where it is, the link opens outside. */
  let { href, children, ...rest }: Props = $props();

  function open(event: MouseEvent) {
    // The right button belongs to the menu.
    if (event.button > 1) return;
    event.preventDefault();
    host()
      .openLink(href)
      .catch((error: unknown) => notices.fail(error));
  }
</script>

<a {href} target="_blank" rel="noopener noreferrer" onclick={open} onauxclick={open} {...rest}>{@render children()}</a>
