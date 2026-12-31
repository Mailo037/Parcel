<script lang="ts">
  import { untrack } from "svelte";
  import { features } from "$features";
  import { host } from "$lib/api";
  import type { Gate as GatePage } from "$lib/feature";
  import { direction, language } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import { prefs } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { sidebar } from "$lib/state/sidebar.svelte";
  import { nudge } from "$lib/ui/motion/live";
  import { followHistory } from "./shell/back.svelte";
  import Desktop from "./shell/Desktop.svelte";
  import Overlays from "./shell/Overlays.svelte";
  import { follow } from "./shell/device.svelte";
  import Phone from "./shell/Phone.svelte";

  let { Gate }: { Gate: GatePage | null } = $props();
  let passed = $state(false);
  const open = $derived(passed || !Gate);

  $effect(() => {
    if (open) untrack(start);
  });

  function start() {
    void mailboxes.start().catch((error: unknown) => notices.fail(error));
    for (const feature of features) void feature.start?.();
    host().listen((event) => event.kind === "mail_arrived" && nudge("inbox"));
  }

  const phone = host().phone;
  if (phone) follow(phone);
  if (host().platform === "web") followHistory();

  $effect(() => {
    document.documentElement.lang = language();
    document.documentElement.style.colorScheme = screen.theme;
    document
      .querySelector('meta[name="theme-color"]')
      ?.setAttribute(
        "content",
        screen.phone ? (screen.theme === "dark" ? "#1a2f66" : "#2350c8") : screen.theme === "dark" ? "#0b1220" : "#c8d6ee",
      );
  });

  $effect(() => host().drawn?.(screen.theme));

  const typing = (target: EventTarget | null) =>
    target instanceof HTMLElement && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName));

  function keys(event: KeyboardEvent) {
    if (event.key === "Tab" && !event.defaultPrevented) layers.tab(event);
    if (!open) return;
    if (event.key === "Escape") {
      if (layers.closeTop()) event.preventDefault();
      return;
    }
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "b") {
      event.preventDefault();
      sidebar.toggle();
      return;
    }
    // While somebody writes, the same keys take back what was typed.
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "z" && !typing(event.target)) {
      if (notices.toastOpen && notices.toast.undo) {
        event.preventDefault();
        notices.undo();
      }
      return;
    }
    if (event.ctrlKey || event.metaKey || event.altKey || typing(event.target) || layers.count > 0) return;
    for (const feature of features) {
      const act = feature.keys?.[event.key.length === 1 ? event.key.toLowerCase() : event.key];
      if (act) {
        event.preventDefault();
        act();
        return;
      }
    }
  }

  /** The browser's own menu stays only where text can be copied or pasted. */
  function noMenu(event: MouseEvent) {
    const target = event.target as HTMLElement;
    if (!typing(target) && !target.closest("[data-selectable]")) event.preventDefault();
  }
</script>

<svelte:window onkeydown={keys} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="app"
  dir={direction()}
  data-theme={screen.theme}
  data-layout={screen.phone ? "phone" : "desktop"}
  data-density={prefs.density}
  data-side={sidebar.open}
  data-platform={host().platform}
  oncontextmenu={noMenu}
>
  {#if open}
    {#if screen.phone}<Phone />{:else}<Desktop />{/if}
    {#each features as feature (feature.id)}
      {#if feature.Layers}<feature.Layers />{/if}
    {/each}
  {:else if Gate}
    <Gate onpass={() => (passed = true)} />
  {/if}
  <Overlays />
</div>
