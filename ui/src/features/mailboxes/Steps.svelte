<script lang="ts">
  import type { Snippet } from "svelte";
  import { number } from "$lib/i18n";

  /** Short numbered steps. A step may bring a button. */
  let { steps }: { steps: { text: string; more?: Snippet }[] } = $props();
</script>

<ol class="steps">
  {#each steps as step, index (step.text)}
    <li>
      <i aria-hidden="true">{number(index + 1)}</i><span>{step.text}</span>
      {#if step.more}{@render step.more()}{/if}
    </li>
  {/each}
</ol>
