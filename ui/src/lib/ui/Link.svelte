<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAnchorAttributes } from "svelte/elements";
  import { linkMenu, openLink, plainLink } from "$lib/links";
  import { holds } from "$lib/state/menu.svelte";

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
    openLink(href);
  }
</script>

<a
  {href}
  target="_blank"
  rel="noopener noreferrer"
  onclick={open}
  onauxclick={open}
  {@attach holds(
    () => linkMenu(href),
    () => plainLink(href),
  )}
  {...rest}
>
  {@render children()}
</a>
