<script lang="ts">
  import { box } from "$features/inbox/box.svelte";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { arrives, leaves } from "$lib/ui/elastic";
  import Field from "$lib/ui/Field.svelte";
  import { search } from "./search.svelte";
  import Suggestions from "./Suggestions.svelte";

  /** The search of the desktop, in the middle of the title bar. Before typing, a panel below it suggests what to search. */
  let input: HTMLInputElement | undefined = $state();
  let wrap: HTMLElement;
  let inside = $state(false);
  const panel = $derived(inside && !search.text);
  const down = () => ({ y: -1 });

  search.focus = () => {
    input?.focus();
    input?.select();
  };

  /** The arrow keys go through the results while the keyboard stays in the field. */
  function step(by: 1 | -1) {
    const at = box.rows.findIndex((row) => row.id === box.selected);
    const row = at < 0 ? box.rows[0] : box.rows[at + by];
    if (!row) return;
    void box.show(row);
    document.querySelector(`.rows:not([inert]) [data-mail="${row.id}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function keys(event: KeyboardEvent) {
    if (event.key === "Enter") {
      search.keep();
    } else if (event.key === "Escape") {
      event.stopPropagation();
      if (search.open || search.text) search.end();
      else input?.blur();
    } else if ((event.key === "ArrowDown" || event.key === "ArrowUp") && !panel && box.lens) {
      event.preventDefault();
      step(event.key === "ArrowDown" ? 1 : -1);
    } else if (event.key === "ArrowDown" && panel) {
      event.preventDefault();
      wrap.querySelector<HTMLElement>(".spanel button")?.focus();
    }
  }

  /** Up and down inside of the panel, and back into the field above its first entry. */
  function panelKeys(event: KeyboardEvent) {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const all = [...wrap.querySelectorAll<HTMLElement>(".spanel button")];
    const at = all.indexOf(document.activeElement as HTMLElement) + (event.key === "ArrowDown" ? 1 : -1);
    if (at < 0) input?.focus();
    else all[Math.min(at, all.length - 1)]?.focus();
  }

  /** Escape ends a search from anywhere, once nothing else lies on top. */
  function anywhere(event: KeyboardEvent) {
    if (event.key === "Escape" && search.open && !event.defaultPrevented && layers.count === 0) search.end();
  }
</script>

<svelte:window onkeydown={anywhere} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="sfield"
  bind:this={wrap}
  data-show={mailboxes.all.length > 0}
  onfocusin={() => (inside = true)}
  onfocusout={(event) => {
    if (!wrap.contains(event.relatedTarget as Node | null)) inside = false;
  }}
  onkeydown={(event) => event.target !== input && panel && panelKeys(event)}
>
  <Field
    look="search"
    label={t("search.label")}
    placeholder={t("search.label")}
    value={search.text}
    bind:input
    oninput={(event) => search.type(event.currentTarget.value)}
    onkeydown={keys}
    onclear={() => {
      search.end();
      input?.focus();
    }}
  />
  {#if panel}
    <div class="spanel panel" in:arrives={{ way: down, far: 8 }} out:leaves={{ way: down, far: 8 }}>
      <Suggestions onpick={() => input?.blur()} />
    </div>
  {/if}
</div>
