<script lang="ts">
  import { t } from "$lib/i18n";
  import { linkHead, linkMenu, openLink } from "$lib/links";
  import { holds } from "$lib/state/menu.svelte";
  import { prefs } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import { looks } from "./looks.svelte";
  import { buildDoc, edgeOf, foldQuotes, hasOwnColours, holdPlaces, paperFor } from "./mailDoc";

  let { id, html }: { id: number; html: string } = $props();

  /** Below this, letters are too small to read. The rest scrolls sideways. */
  const SMALLEST = 0.5;
  const TALLEST = 60_000;
  const SAFE = /^(https?|mailto|tel):/i;

  let frame: HTMLIFrameElement;
  let height = $state(0);
  const own = $derived(hasOwnColours(html));
  const look = $derived(paperFor(own, screen.theme === "dark", looks.turned.has(id)));
  const size = $derived(prefs.density === "compact" ? 15 : 16);
  const srcdoc = $derived(buildDoc(html, { ...look, pictures: looks.pictures.has(id), size }));

  $effect(() => {
    void srcdoc;
    let stop = false;
    let turn = 0;
    let observer: ResizeObserver | undefined;
    // Percentages inside a mail can push the frame, which pushes them again. After a while it has to be enough.
    let grown = 0;
    let since = 0;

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
      // On white paper the text starts below the subject, as it does everywhere else.
      root.style.setProperty("--side", getComputedStyle(frame).getPropertyValue("--side"));
      foldQuotes(doc, t("mail.quote_show"));
      if (!looks.pictures.has(id)) holdPlaces(doc);
      const edge = look.paper === "open" ? null : edgeOf(doc);
      if (edge !== null) {
        root.dataset.full = "";
        // Without this, white shines through at the round corners of the frame.
        root.style.background = edge;
      }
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

      const measure = () => {
        root.style.zoom = "1";
        const wanted = root.scrollWidth;
        const room = root.clientWidth;
        const scale = wanted > room + 1 ? Math.max(SMALLEST, room / wanted) : 1;
        root.style.zoom = String(scale);
        // A scroll bar at the bottom covers a part of the frame.
        const bar = wanted * scale > room + 1 ? Math.max(0, frame.clientHeight - root.clientHeight) : 0;
        // scrollHeight never gets smaller again, the body does.
        const next = Math.min(TALLEST, Math.ceil(doc.body.getBoundingClientRect().height) + bar);
        if (next === height) return;
        const now = performance.now();
        if (now - since > 1000) {
          since = now;
          grown = 0;
        }
        if (next > height && ++grown > 30) return observer?.disconnect();
        height = next;
      };
      observer = new ResizeObserver(() => {
        cancelAnimationFrame(turn);
        turn = requestAnimationFrame(measure);
      });
      observer.observe(doc.body);
      observer.observe(frame);
      measure();

      doc.addEventListener("click", follow);
      doc.addEventListener("auxclick", follow);
      doc.addEventListener("contextmenu", openMenu);
      doc.addEventListener("keydown", passKey);
    };
    start();
    return () => {
      stop = true;
      observer?.disconnect();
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
  style:height="{height}px"
  style:color-scheme={look.dark ? "dark" : "light"}
></iframe>
