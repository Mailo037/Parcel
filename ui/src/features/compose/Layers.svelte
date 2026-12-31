<script lang="ts">
  import { tone } from "$lib/ui/stamps";
  import { t } from "$lib/i18n";
  import { layers } from "$lib/state/layers.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { notices } from "$lib/state/notices.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { desk } from "./desk.svelte";
  import DesktopLetter from "./DesktopLetter.svelte";
  import FileSheets from "./FileSheets.svelte";
  import PhoneLetter from "./PhoneLetter.svelte";
  import SenderMenu from "./SenderMenu.svelte";

  let page: HTMLElement | undefined = $state();
  let dragging = $state(false);
  const letter = $derived(desk.letter);
  const paper = $derived(tone(letter ? mailboxes.get(letter.account) : undefined));

  $effect(() => {
    if (screen.phone && desk.open) return layers.push(() => desk.close(), page);
  });

  // The head has the light paper colour of the mailbox, so the symbols of the phone above it turn dark.
  $effect(() => {
    if (!screen.phone || !desk.open) return;
    screen.lightTop = true;
    return () => (screen.lightTop = false);
  });

  $effect(() => {
    if (!letter || !desk.open) return;
    void letter.content;
    letter.saver.soon();
  });

  // Looks at the clock while a mail is open: a chosen time can pass, and "Tomorrow" becomes "Today".
  $effect(() => {
    if (!desk.open) return;
    const timer = setInterval(() => desk.timeIsOver(), 15_000);
    return () => clearInterval(timer);
  });

  // The mailbox may be removed while somebody writes from it.
  $effect(() => {
    const first = mailboxes.all[0];
    if (letter && desk.open && first && !mailboxes.get(letter.account)) letter.account = first.id;
  });

  function saveNow() {
    if (desk.open) void letter?.saver.now().catch(() => {});
  }

  function keys(event: KeyboardEvent) {
    if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey)) return;
    event.preventDefault();
    desk.send();
  }

  /** Text from a program such as a spreadsheet comes with a picture of itself. Then only the text counts. */
  function paste(event: ClipboardEvent) {
    const files = [...(event.clipboardData?.files ?? [])];
    if (files.length === 0 || event.clipboardData?.types.includes("text/plain")) return;
    event.preventDefault();
    letter?.files.add(files);
  }

  const holdsFiles = (event: DragEvent) => desk.open && event.dataTransfer?.types.includes("Files");

  function dragOver(event: DragEvent) {
    if (!holdsFiles(event)) return;
    event.preventDefault();
    dragging = true;
  }

  function drop(event: DragEvent) {
    dragging = false;
    if (!holdsFiles(event)) return;
    event.preventDefault();
    const items = [...event.dataTransfer!.items].filter((item) => item.kind === "file");
    // A folder looks like a file until somebody reads it.
    const isFolder = (item: DataTransferItem) => item.webkitGetAsEntry()?.isDirectory ?? false;
    letter?.files.add(items.flatMap((item) => (isFolder(item) ? [] : (item.getAsFile() ?? []))));
    if (items.some(isFolder)) notices.say(t("compose.no_folders"));
  }

  function stay(event: BeforeUnloadEvent) {
    if (desk.unfinished) event.preventDefault();
  }
</script>

<svelte:window
  onpagehide={saveNow}
  onbeforeunload={stay}
  ondragover={dragOver}
  ondragleave={(event) => event.relatedTarget === null && (dragging = false)}
  ondrop={drop}
/>
<svelte:document onvisibilitychange={() => document.hidden && saveNow()} />

{#snippet content()}
  {#if letter}
    <div class="cpage" role="presentation" onkeydown={keys} onpaste={paste}>
      {#key letter}
        {#if screen.phone}<PhoneLetter {letter} />{:else}<DesktopLetter {letter} />{/if}
      {/key}
      <p class="cdrop" data-show={dragging}><Icon name="clip" />{t("compose.drop")}</p>
    </div>
  {/if}
{/snippet}

{#if screen.phone}
  <div
    class="pg pcomp paper"
    bind:this={page}
    role="dialog"
    aria-modal="true"
    aria-label={t("compose.window")}
    data-tone={paper}
    data-open={desk.open}
    inert={!desk.open}
  >
    {@render content()}
  </div>
{:else}
  <Sheet open={desk.open} label={t("compose.window")} look="compose" onclose={() => desk.close()}>{@render content()}</Sheet>
  <SenderMenu />
{/if}
<FileSheets />
