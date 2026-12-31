<script lang="ts">
  import type { Person } from "$lib/api";
  import { findPeople } from "$features/compose/api";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { copy } from "$lib/copy";
  import { t } from "$lib/i18n";
  import { holds } from "$lib/state/menu.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Initials from "$lib/ui/Initials.svelte";
  import { search } from "./search.svelte";

  /** What can be searched before anything is typed: what was searched before, and the people one writes with most. */
  let { onpick }: { onpick?: () => void } = $props();
  const PEOPLE = 5;
  let people = $state<Person[]>([]);
  const own = $derived(new Set(mailboxes.all.map((account) => account.address.toLowerCase())));
  const others = $derived(people.filter((person) => !own.has(person.address.toLowerCase())).slice(0, PEOPLE));

  $effect(() => {
    let gone = false;
    findPeople("")
      .then((found) => !gone && (people = found))
      .catch(() => {});
    return () => (gone = true);
  });

  function pick(words: string) {
    search.run(words);
    search.keep();
    onpick?.();
  }
</script>

<div class="suggest">
  {#if search.recent.length > 0}
    <section aria-label={t("search.recent")}>
      <h2>{t("search.recent")}</h2>
      {#each search.recent as words (words)}
        <button
          class="sugg"
          onclick={() => pick(words)}
          {@attach holds(() => [
            [{ text: t("search.again"), icon: "search", act: () => pick(words) }],
            [{ text: t("search.forget"), icon: "x", act: () => search.forget(words) }],
          ])}
        >
          <span class="sico"><Icon name="clock" /></span><span class="stx" dir="auto">{words}</span>
        </button>
      {/each}
    </section>
  {/if}
  {#if others.length > 0}
    <section aria-label={t("search.people")}>
      <h2>{t("search.people")}</h2>
      {#each others as person (person.address)}
        <button
          class="sugg"
          aria-label={t("search.with", { name: person.name || person.address })}
          onclick={() => pick(person.address)}
          {@attach holds(() => [
            [
              { text: t("search.with", { name: person.name || person.address }), icon: "search", act: () => pick(person.address) },
              { text: t("common.copy"), icon: "copy", act: () => copy(person.address) },
            ],
          ])}
        >
          <Initials name={person.name || person.address} tone="other" />
          <span class="stx">
            {#if person.name}<strong dir="auto">{person.name}</strong>{/if}<span dir="ltr">{person.address}</span>
          </span>
        </button>
      {/each}
    </section>
  {/if}
  {#if search.recent.length === 0 && others.length === 0}
    <p class="shint">{t("search.hint")}</p>
  {/if}
</div>
