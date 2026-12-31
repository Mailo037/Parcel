<script lang="ts">
  import { untrack } from "svelte";
  import { t } from "$lib/i18n";
  import { linkHead, linkMenu, openLink } from "$lib/links";
  import { holds } from "$lib/state/menu.svelte";
  import { prefs } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { followSize } from "./frameSize";
  import { looks } from "./looks.svelte";
  import { arrangeTexts, buildDoc, edgeOf, foldQuotes, hasOwnColours, holdPlaces, paperFor } from "./mailDoc";

  let { id, html }: { id: number; html: string } = $props();

  const SAFE = /^(https?|mailto|tel):/i;

  let frame: HTMLIFrameElement;
  const own = $derived(hasOwnColours(html));
  const look = $derived(paperFor(own, screen.theme === "dark", looks.turned.has(id)));
  const size = $derived(prefs.density === "compact" ? "15px" : "16px");
  const srcdoc = $derived(buildDoc(html, { ...look, pictures: looks.pictures.has(id) }));

  /** Takes over what depends on the view. The mail itself stays as it is, so nothing loads again. */
  function suit(doc: Document) {
    const root = doc.documentElement;
    root.style.setProperty("--size", size);
    // On white paper the text starts below the subject, as it does everywhere else.
    root.style.setProperty("--side", getComputedStyle(frame).getPropertyValue("--side"));
    delete root.dataset.full;
    root.style.background = "";
    const edge = look.paper === "open" ? null : edgeOf(doc);
    if (edge === null) return;
    root.dataset.full = "";
    // Without this, white shines through at the round corners of the frame.
    root.style.background = edge;
  }

  $effect(() => {
    void size;
    const doc = frame.contentDocument;
    // Between two mails the frame has a document without anything in it.
    if (doc?.documentElement?.dataset.seen) untrack(() => suit(doc));
  });

  $effect(() => {
    void srcdoc;
    let stop = false;
    let turn = 0;
    let unfollow = () => {};

    const start = () => {
      if (stop) return;
      const doc = frame.contentDocument;
      // The load event would wait for every picture. The document is there much earlier.
      if (!doc?.body || doc.URL !== "about:srcdoc" || doc.readyState === "loading" || doc.documentElement.dataset.seen) {
        turn = requestAnimationFrame(start);
        return;
      }
      const root = doc.documentElement;
      root.dataset.seen = "1";
      foldQuotes(doc, t("mail.quote_show"));
      if (!looks.pictures.has(id)) holdPlaces(doc);
      arrangeTexts(doc);
      untrack(() => suit(doc));
      for (const link of doc.querySelectorAll<HTMLAnchorElement>("a[href]")) {
        // The text of a link can lie about where it goes. The title says it.
        const href = link.getAttribute("href")!;
        link.title = linkHead(href).join("");
        link.target = "_blank";
        link.rel = "noopener noreferrer";
        if (SAFE.test(href))
          holds(
            () => linkMenu(href),
            () => linkHead(href),
          )(link);
      }

      unfollow = followSize(frame, doc);

      doc.addEventListener("click", follow);
      doc.addEventListener("auxclick", follow);
      doc.addEventListener("contextmenu", openMenu);
      doc.addEventListener("keydown", passKey);
    };
    start();
    return () => {
      stop = true;
      unfollow();
      cancelAnimationFrame(turn);
    };
  });

  // WebKit does not run these inside a frame without scripts. There `target` opens the link.
  function follow(event: MouseEvent) {
    const link = (event.target as Element | null)?.closest?.("a[href]");
    if (!link || event.button > 1) return;
    event.preventDefault();
    const url = link.getAttribute("href")!;
    if (SAFE.test(url)) openLink(url);
  }

  /** A right click opens the menu of the mail, as it does around the frame. With marked text the browser's own menu can copy it. */
  function openMenu(event: MouseEvent) {
    const touch = (event as PointerEvent).pointerType === "touch";
    if (touch || frame.contentDocument?.getSelection()?.toString()) return;
    event.preventDefault();
    const box = frame.getBoundingClientRect();
    const place = { clientX: box.left + event.clientX, clientY: box.top + event.clientY };
    frame.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, ...place }));
  }

  /** Shortcuts and Escape work on after a click into the mail. */
  function passKey(event: KeyboardEvent) {
    if (!window.dispatchEvent(new KeyboardEvent("keydown", event))) event.preventDefault();
    else if (event.key === " " && event.target === frame.contentDocument?.body) turnPage(event);
  }

  /** Arrow keys and PageDown scroll the letter around the frame by themselves. Chromium forgets the space bar. */
  function turnPage(event: KeyboardEvent) {
    const letter = frame.closest(".scroll");
    if (!letter || event.ctrlKey || event.altKey || event.metaKey) return;
    event.preventDefault();
    const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
    letter.scrollBy({ top: letter.clientHeight * (event.shiftKey ? -0.875 : 0.875), behavior: calm || event.repeat ? "auto" : "smooth" });
  }
</script>

<iframe
  bind:this={frame}
  class="mailframe"
  title={t("mail.content")}
  {srcdoc}
  sandbox="allow-same-origin allow-popups allow-popups-to-escape-sandbox"
  referrerpolicy="no-referrer"
  allow=""
  data-paper={look.paper}
  style:color-scheme={look.dark ? "dark" : "light"}
></iframe>
