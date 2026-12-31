<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import Spinner from "./Spinner.svelte";

  interface Props extends HTMLButtonAttributes {
    /**
     * `main` is the one thing to do on a screen, `danger` cannot be undone easily, `warn` leads to such a question.
     * `filter` is small and narrows a list down while it is `active`.
     * `blank` stands on the blue head of the phone and looks like an empty field. It opens what it names, such as the search.
     */
    kind?: "plain" | "main" | "danger" | "warn" | "filter" | "blank";
    /** Only for `filter`. */
    active?: boolean;
    icon?: IconName;
    /** The button is working. It turns a small wheel and does not react. */
    waiting?: boolean;
    children: Snippet;
  }
  let { kind = "plain", icon, waiting = false, active, children, disabled, ...rest }: Props = $props();
</script>

<button
  type="button"
  class={["btn", kind !== "plain" && kind]}
  data-wait={waiting}
  data-on={active}
  aria-pressed={active}
  aria-busy={waiting}
  disabled={disabled || waiting}
  {...rest}
>
  {#if waiting}<Spinner />{:else if icon}<Icon name={icon} />{/if}{@render children()}
</button>
