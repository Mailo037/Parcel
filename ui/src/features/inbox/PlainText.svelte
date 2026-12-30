<script lang="ts">
  import { SvelteSet } from "svelte/reactivity";
  import { t } from "$lib/i18n";
  import IconButton from "$lib/ui/IconButton.svelte";
  import LinkedText from "./LinkedText.svelte";
  import { parts } from "./quotes";

  let { text }: { text: string } = $props();
  const found = $derived(parts(text));
  const unfolded = new SvelteSet<number>();

  const flip = (index: number) => {
    if (!unfolded.delete(index)) unfolded.add(index);
  };
</script>

<div class="plain" dir="auto" data-selectable>
  {#each found as part, index (index)}
    {#if part.kind === "text"}
      {#each part.paragraphs as paragraph, line (line)}<p dir="auto"><LinkedText text={paragraph} /></p>{/each}
    {:else}
      {const open = $derived(!part.folded || unfolded.has(index))}
      {#if part.folded}
        <IconButton
          look="fold"
          icon="more"
          label={open ? t("mail.quote_hide") : t("mail.quote_show")}
          aria-expanded={open}
          onclick={() => flip(index)}
        />
      {/if}
      <div class="unf" data-open={open} inert={!open}>
        <blockquote>
          {#each part.paragraphs as { depth, text: quoted }, line (line)}
            <p dir="auto" style:--depth={Math.min(depth, 6) - 1}><LinkedText text={quoted} /></p>
          {/each}
        </blockquote>
      </div>
    {/if}
  {/each}
</div>
