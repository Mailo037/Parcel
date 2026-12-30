<script lang="ts">
  import { features } from "$features";
  import type { Mail } from "$lib/api";
  import { t } from "$lib/i18n";
  import HtmlFrame from "./HtmlFrame.svelte";
  import { looks } from "./looks.svelte";
  import PlainText from "./PlainText.svelte";

  let { mail }: { mail: Mail } = $props();
  const tops = features.flatMap((feature) => feature.MailTop ?? []);
  const blocked = $derived(Boolean(mail.body.html) && mail.body.remote_images && !looks.pictures.has(mail.id));
</script>

{#each tops as Top, index (index)}<Top {mail} />{/each}
{#if mail.body.html}
  <div class="unf" data-open={blocked} inert={!blocked}>
    <div>
      <p class="pictures">
        <span>{t("mail.pictures_off")}</span>
        <button class="lnk" onclick={() => looks.pictures.add(mail.id)}>{t("mail.pictures_load")}</button>
      </p>
    </div>
  </div>
  <HtmlFrame id={mail.id} html={mail.body.html} />
{:else}
  <PlainText text={mail.body.text} />
{/if}
