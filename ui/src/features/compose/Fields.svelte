<script lang="ts">
  import { fade } from "svelte/transition";
  import { t } from "$lib/i18n";
  import { desk } from "./desk.svelte";
  import type { Letter } from "./letter.svelte";
  import { fold } from "./motion";
  import PeopleField from "./PeopleField.svelte";

  let { letter }: { letter: Letter } = $props();
  const id = $props.id();

  function openMore() {
    letter.more = true;
    desk.wanted = "cc";
  }
</script>

<PeopleField {letter} field="to" label={t("mail.to")} autofocus={letter.people.to.length === 0}>
  {#if !letter.more}
    <button class="cmore" out:fade={{ duration: 160 }} onclick={openMore}>{t("compose.more_people")}</button>
  {/if}
</PeopleField>
{#if letter.more}
  <div class="cfold" transition:fold>
    <PeopleField {letter} field="cc" label={t("compose.cc")} />
    <PeopleField {letter} field="bcc" label={t("compose.bcc")} />
  </div>
{/if}
<div class="cfld">
  <label for={id}>{t("compose.subject")}</label>
  <input {id} class="cbox" type="text" autocomplete="off" dir={letter.subject ? "auto" : undefined} bind:value={letter.subject} />
</div>
