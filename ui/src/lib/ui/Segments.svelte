<script lang="ts" generics="T extends string">
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import { marked } from "./marks.svelte";

  interface Props {
    label: string;
    value: T;
    options: { id: T; name: string; icon?: IconName }[];
    onchange: (id: T) => void;
  }
  let { label, value, options, onchange }: Props = $props();
</script>

<div class="seg" role="radiogroup" aria-label={label} {@attach marked(() => value)}>
  <span class="spot" aria-hidden="true"></span>
  {#each options as option (option.id)}
    <button type="button" role="radio" aria-checked={option.id === value} data-on={option.id === value} onclick={() => onchange(option.id)}>
      {#if option.icon}<Icon name={option.icon} />{/if}<span>{option.name}</span>
    </button>
  {/each}
</div>
