<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  interface Props extends HTMLButtonAttributes {
    /** `main` is the one thing to do on a screen, `danger` cannot be undone easily. */
    kind?: "plain" | "main" | "danger";
    icon?: IconName;
    /** The button is working. It stays in place and does not react. */
    waiting?: boolean;
    children: Snippet;
  }
  let { kind = "plain", icon, waiting = false, children, disabled, ...rest }: Props = $props();
</script>

<button
  type="button"
  class={["btn", kind !== "plain" && kind]}
  data-wait={waiting}
  aria-busy={waiting}
  disabled={disabled || waiting}
  {...rest}
>
  {#if icon}<Icon name={icon} />{/if}{@render children()}
</button>
