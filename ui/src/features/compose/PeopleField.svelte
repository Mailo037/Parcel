<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import type { Snippet } from "svelte";
  import type { Person } from "$lib/api";
  import { t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Initials from "$lib/ui/Initials.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import { findPeople } from "./api";
  import { desk } from "./desk.svelte";
  import type { Field, Letter } from "./letter.svelte";
  import { isAddress, parsePeople, personName, personText, takeFinished } from "./people";

  interface Props {
    letter: Letter;
    field: Field;
    label: string;
    /** Gets the keyboard when the window opens. */
    autofocus?: boolean;
    /** Stands at the end of the row. */
    children?: Snippet;
  }
  let { letter, field, label, autofocus = false, children }: Props = $props();

  const PAUSE = 120;
  const MOST = 6;
  const id = $props.id();
  let row: HTMLElement;
  let list: HTMLElement;
  let input: HTMLInputElement;
  let hints: HTMLElement;
  /** What a screen reader says after somebody came or went. */
  let said = $state("");

  const people = $derived(letter.people[field]);
  const typed = $derived(letter.typed[field]);

  /** People who fit to what is typed, and the words they belong to. */
  let found = $state.raw<{ words: string; people: Person[] }>({ words: "", people: [] });
  let open = $state(false);
  let marked = $state(0);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let turn = 0;
  /** Enter must never take somebody who only fits to what was typed before. */
  const choice = $derived(open && found.words === typed.trim() ? found.people[marked] : undefined);

  $effect(() => {
    if (desk.wanted !== field) return;
    desk.wanted = null;
    // A wrong address may be far up in a long list, and the keyboard brings it into sight.
    const wrong = list.querySelector<HTMLElement>('.piece[data-wrong="true"] > button');
    (wrong ?? input).focus();
  });

  // The suggestions end at the edge of the window, and the marked one is always in sight.
  $effect(() => {
    const page = open && row.closest(".cpage")?.getBoundingClientRect();
    if (page) hints.style.setProperty("--room", `${Math.max(150, page.bottom - row.getBoundingClientRect().bottom - 12)}px`);
  });
  $effect(() => {
    if (open) hints.children[marked]?.scrollIntoView({ block: "nearest" });
  });

  // Above the keyboard of a phone there is little room for the list, so the field moves to the top. Afterwards all fields
  // are back, because the page would otherwise snap to the text and leave the keyboard in a field out of sight.
  $effect(() => {
    const page = open && row.closest(".snaps");
    if (!page) return;
    const show = (el: Element) => (page.scrollTop += el.getBoundingClientRect().top - page.getBoundingClientRect().top);
    show(row);
    return () => {
      show(row.closest(".cflds")!);
      row.scrollIntoView({ block: "nearest" });
    };
  });

  function close() {
    clearTimeout(timer);
    turn += 1;
    open = false;
  }

  function search() {
    clearTimeout(timer);
    const words = typed.trim();
    if (!words) return close();
    const mine = ++turn;
    timer = setTimeout(() => {
      void findPeople(words).then(
        (all) => {
          if (mine !== turn) return;
          const here = people.map((person) => person.address);
          const hits = all.filter((person) => !here.includes(person.address)).slice(0, MOST);
          open = hits.length > 0;
          if (!open) return;
          found = { words, people: hits };
          const same = hits.findIndex((person) => person.address.toLowerCase() === words.toLowerCase());
          marked = isAddress(words) ? same : 0;
        },
        () => {},
      );
    }, PAUSE);
  }

  function add(more: Person[]) {
    if (more.length > 0) said = t("compose.added_person", { name: more.map(personName).join(", ") });
    letter.add(field, more);
    letter.typed[field] = "";
    close();
  }

  const settle = () => add(parsePeople(typed));

  function typing(event: Event) {
    // The keyboard of a phone loses track when the text changes in the middle of a word.
    if (!(event instanceof InputEvent && event.isComposing)) {
      const { people: done, rest } = takeFinished(typed);
      letter.add(field, done);
      letter.typed[field] = rest;
    }
    search();
  }

  function paste(event: ClipboardEvent) {
    const text = event.clipboardData?.getData("text/plain") ?? "";
    const left = parsePeople(typed.slice(0, input.selectionStart ?? 0) + typed.slice(input.selectionEnd ?? 0));
    const more = parsePeople(text);
    // Whoever is in the middle of an address goes on in the text. A list has people of its own.
    const goesOn = left.some((person) => !isAddress(person.address)) && more.length < 2;
    if (goesOn || !more.some((person) => isAddress(person.address))) return;
    event.preventDefault();
    add([...left, ...more]);
  }

  function remove(person: Person) {
    const pieces = [...list.querySelectorAll<HTMLElement>(".piece > button:first-child")];
    const at = pieces.indexOf(document.activeElement as HTMLElement);
    letter.remove(field, person);
    said = t("compose.removed_person", { name: personName(person) });
    if (at >= 0) (pieces[at + 1] ?? input).focus();
  }

  /** Makes a piece text again, so that it can be corrected. */
  function edit(person: Person) {
    settle();
    letter.remove(field, person);
    letter.typed[field] = personText(person);
    input.focus();
  }

  /** The arrow keys go through the pieces and back into the text. */
  function step(event: KeyboardEvent, from: number): void {
    const rtl = getComputedStyle(row).direction === "rtl";
    const by = event.key === "ArrowLeft" ? -1 : event.key === "ArrowRight" ? 1 : 0;
    const pieces = list.querySelectorAll<HTMLElement>(".piece > button:first-child");
    const next = from + (rtl ? -by : by);
    if (by === 0 || next < 0 || next > pieces.length) return;
    event.preventDefault();
    (pieces[next] ?? input).focus();
  }

  function pieceKeys(event: KeyboardEvent, person: Person, index: number) {
    if (event.key === "Backspace" || event.key === "Delete") {
      event.preventDefault();
      remove(person);
    } else step(event, index);
  }

  function inputKeys(event: KeyboardEvent) {
    if (event.isComposing || event.ctrlKey || event.metaKey || event.altKey) return;
    const count = found.people.length;
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      if (!open) return;
      event.preventDefault();
      marked = event.key === "ArrowDown" ? (marked + 1) % count : (Math.max(marked, 0) - 1 + count) % count;
    } else if (event.key === "Enter" || (event.key === "Tab" && !event.shiftKey && choice)) {
      event.preventDefault();
      if (choice) add([choice]);
      else settle();
    } else if (event.key === "Escape" && open) {
      event.stopPropagation();
      close();
    } else if (event.key === "Backspace" && typed === "" && people.length > 0) {
      event.preventDefault();
      remove(people.at(-1)!);
    } else if (input.selectionStart === 0 && input.selectionEnd === 0) step(event, people.length);
  }

  /** When the whole window loses the keyboard, the person comes back to the same half word. */
  function leave() {
    if (document.activeElement !== input) settle();
  }

  /** A click on a piece or on a suggestion leaves the keyboard where it is. */
  const stay = (event: MouseEvent) => event.preventDefault();
</script>

<div class="cfld" bind:this={row}>
  <label for={id}>{label}</label>
  <div class="cbox">
    <div class="scroll pieces" bind:this={list} {@attach fadeEdges}>
      {#each people as person, index (person)}
        {const wrong = $derived(!isAddress(person.address))}
        <span class="piece" data-wrong={wrong}>
          <button
            tabindex="-1"
            title={personText(person)}
            aria-label={t(wrong ? "compose.correct_person" : "compose.change_person", { name: personName(person) })}
            onkeydown={(event) => pieceKeys(event, person, index)}
            onmousedown={stay}
            onclick={() => edit(person)}
          >
            {#if wrong}<Icon name="alert" />{/if}<span dir="auto">{personName(person)}</span>
          </button>
          <button
            tabindex="-1"
            aria-label={t("compose.remove_person", { name: personName(person) })}
            onmousedown={stay}
            onclick={() => remove(person)}
          >
            <Icon name="x" />
          </button>
        </span>
      {/each}
      <input
        {id}
        type="text"
        inputmode="email"
        autocomplete="off"
        autocapitalize="off"
        spellcheck="false"
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls="{id}-list"
        aria-activedescendant={open && marked >= 0 ? `${id}-${marked}` : undefined}
        aria-describedby="{id}-who"
        aria-invalid={people.some((person) => !isAddress(person.address))}
        data-autofocus={autofocus || undefined}
        data-typed={typed !== ""}
        placeholder={people.length === 0 ? t("compose.person_hint") : undefined}
        bind:this={input}
        bind:value={letter.typed[field]}
        oninput={typing}
        oncompositionend={typing}
        onpaste={paste}
        onkeydown={inputKeys}
        onblur={leave}
      />
    </div>
    {@render children?.()}
    <span hidden id="{id}-who">{people.map(personName).join(", ")}</span>
    <span class="unseen" aria-live="polite">{said}</span>
  </div>
  <div class="hints" bind:this={hints} id="{id}-list" role="listbox" aria-label={t("compose.suggestions")} data-open={open}>
    {#each found.people as person, index (person.address)}
      <!-- svelte-ignore a11y_click_events_have_key_events (the keys are handled in the field) -->
      <div
        class="hint"
        id="{id}-{index}"
        role="option"
        tabindex="-1"
        aria-selected={index === marked}
        data-on={index === marked}
        onmousedown={stay}
        onmousemove={() => (marked = index)}
        onclick={() => add([person])}
      >
        <Initials name={personName(person)} tone={tone(mailboxes.get(letter.account))} />
        <span>
          <b><bdi>{personName(person)}</bdi></b>
          {#if person.name}<em>{person.address}</em>{/if}
        </span>
      </div>
    {/each}
  </div>
</div>
