<script lang="ts">
  import { online } from "svelte/reactivity/window";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { menu } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { helpMailbox, inTrouble, troubleText } from ".";
  import { firstLoad } from "./connect.svelte";

  interface Note {
    kind: "trouble" | "loading" | "offline";
    text: string;
  }

  /** One line above the list, about the mailboxes that the list shows. The most important thing wins. */
  const shown = $derived(mailboxes.all.filter((account) => !place.account || account.id === place.account));
  const troubled = $derived(shown.filter(inTrouble));
  const note = $derived.by((): Note | null => {
    const [first] = troubled;
    if (first) {
      const text = troubled.length === 1 ? troubleText(first) : t("mailboxes.trouble_many", { n: troubled.length });
      return { kind: "trouble", text };
    }
    const away = shown.filter((account) => account.state.kind === "offline");
    if (shown.length > 0 && (away.length === shown.length || online.current === false))
      return { kind: "offline", text: t("mailboxes.offline") };
    const fresh = shown.find((account) => firstLoad.has(account.id) && account.state.kind === "syncing");
    // While the list is still empty, it says so itself in large letters.
    if (fresh && !mailboxes.firstDownload(place.account))
      return { kind: "loading", text: t("mailboxes.loading_name", { name: fresh.name }) };
    if (away[0]) return { kind: "offline", text: t("mailboxes.offline_one", { name: away[0].name }) };
    return null;
  });
  /** The words stay while the line folds away. */
  let last = $state.raw<Note | null>(null);

  $effect.pre(() => {
    if (note) last = note;
  });
  $effect(() => {
    for (const account of mailboxes.all) if (account.state.kind === "ready") firstLoad.delete(account.id);
  });

  function help(event: MouseEvent & { currentTarget: HTMLElement }) {
    const [first] = troubled;
    if (troubled.length === 1) helpMailbox(first!);
    else
      menu.under(event.currentTarget, [
        troubled.map((account) => ({ text: troubleText(account), icon: "alert", act: () => helpMailbox(account) })),
      ]);
  }
</script>

<div class="unf" data-open={note !== null} inert={note === null}>
  <div role="status">
    {#if last?.kind === "trouble"}
      <button class="mbnote" onclick={help}><Icon name="alert" /><span>{last.text}</span><Icon name="right" /></button>
    {:else if last}
      <p class="mbnote">
        {#if last.kind === "loading"}<Spinner />{/if}<span>{last.text}</span>
      </p>
    {/if}
  </div>
</div>
