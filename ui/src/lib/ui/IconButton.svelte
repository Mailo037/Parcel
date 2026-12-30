<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  interface Props extends HTMLButtonAttributes {
    icon?: IconName;
    /** Read out by screen readers and shown as a tooltip. */
    label: string;
    size?: "sm" | "md";
    /** Class of another family of icon buttons, such as `pib` in a phone header. */
    look?: string;
    danger?: boolean;
    active?: boolean;
    children?: Snippet;
  }
  let { icon, label, size = "md", look = "ib", danger = false, active, children, ...rest }: Props = $props();
</script>

<button
  type="button"
  class={[look, size === "sm" && "sm", danger && "danger", icon === "star" && "starb"]}
  data-on={active}
  aria-label={label}
  aria-pressed={active}
  title={label}
  {...rest}
>
  {#if children}{@render children()}{:else if icon}<Icon name={icon} on={active} />{/if}
</button>
