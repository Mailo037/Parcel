<script lang="ts">
  import { SvelteSet } from "svelte/reactivity";
  import { t } from "$lib/i18n";
  import IconButton from "$lib/ui/IconButton.svelte";
  import { directionOf } from "./direction";
  import LinkedText from "./LinkedText.svelte";
  import { MANY, parts } from "./quotes";

  let { text }: { text: string } = $props();
  const found = $derived(parts(text));
  const links = $derived(text.split(/:\/\/|www\.|@/i).length <= MANY);
  const unfolded = new SvelteSet<number>();

  const flip = (index: number) => {
    if (!unfolded.delete(index)) unfolded.add(index);
  };
</script>

<div class="plain" dir={directionOf(text) ?? "ltr"} data-selectable>
  {#each found as part, index (index)}
    {#if part.kind === "text"}
      {#each part.paragraphs as paragraph, line (line)}<LinkedText text={paragraph} {links} />{/each}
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
            <LinkedText text={quoted} {links} depth={Math.min(depth, 6) - 1} />
          {/each}
        </blockquote>
      </div>
    {/if}
  {/each}
</div>
