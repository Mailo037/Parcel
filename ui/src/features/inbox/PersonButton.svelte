<script lang="ts">
  import type { Snippet } from "svelte";
  import { features } from "$features";
  import type { Person } from "$lib/api";
  import { copy } from "$lib/copy";
  import { t } from "$lib/i18n";
  import { holds, menu, type MenuGroups, type MenuHead } from "$lib/state/menu.svelte";

  /** A person in the head of an open mail. A click, a right click and a long press open the same menu. */
  let { person, children }: { person: Person; children: Snippet } = $props();

  const groups = (): MenuGroups => [
    features.flatMap((feature) => feature.personMenu?.(person) ?? []),
    [{ text: t("mail.copy_address"), icon: "copy", act: () => copy(person.address) }],
  ];
  const head = (): MenuHead => (person.name ? [person.name, person.address] : [person.address]);

  /** Opens below the person and starts where the name starts, so it does not reach over the list beside the mail. */
  function open(button: HTMLElement) {
    const box = button.getBoundingClientRect();
    const rtl = getComputedStyle(button).direction === "rtl";
    menu.show(groups(), rtl ? box.right : box.left, box.bottom + 6, { head: head(), ends: rtl });
  }
</script>

<button type="button" class="person" aria-haspopup="menu" onclick={(event) => open(event.currentTarget)} {@attach holds(groups, head)}>
  {@render children()}
</button>
