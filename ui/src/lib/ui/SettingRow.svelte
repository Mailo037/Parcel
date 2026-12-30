<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    /** One quiet sentence below, only when the label is not enough. */
    text?: string;
    /** The switch, button or choice. */
    children: Snippet;
  }
  /** One line of the settings: what it is, and the thing that changes it. */
  let { label, text, children }: Props = $props();
</script>

<div class="setrow">
  <div>
    <b>{label}</b>
    {#if text}<p>{text}</p>{/if}
  </div>
  {@render children()}
</div>
