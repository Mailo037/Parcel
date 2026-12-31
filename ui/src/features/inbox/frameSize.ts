/** Below this, letters are too small to read. The rest scrolls sideways. */
const SMALLEST = 0.5;
/** Browsers lose count of the pixels at some millions. A mail that is taller scrolls inside its frame. */
export const TALLEST = 1_000_000;
/** After so many new heights in a second it is time to look whether the mail pushes its frame. */
const STEPS = 30;

/** Makes the mail as small as it has to be to fit into the width, and tells how much height it needs then. */
function fit(frame: HTMLIFrameElement, doc: Document): number {
  const root = doc.documentElement;
  const over = () => root.scrollWidth - root.clientWidth;
  const tooWide = () => over() > 1;
  let scale = 1;
  let last = Infinity;
  root.style.zoom = "1";
  // Lines and letters do not shrink by exactly the same measure, so the first try can miss by a few pixels.
  // A box that is wider than its room by a fixed measure grows with the room. More tries would only make it smaller.
  for (let tries = 0; tries < 3 && scale > SMALLEST && tooWide() && over() < last / 2; tries += 1) {
    last = over();
    scale = Math.max(SMALLEST, (scale * root.clientWidth) / root.scrollWidth);
    root.style.zoom = String(scale);
  }
  // One pixel too much is nothing to scroll for.
  root.style.overflowX = tooWide() ? "" : "hidden";
  // A scroll bar at the bottom covers a part of the frame.
  const bar = tooWide() ? Math.max(0, frame.clientHeight - root.clientHeight) : 0;
  // The body, because the scrollHeight of the root never gets smaller again. Its own one counts what sticks out of a box
  // with a fixed height.
  const { body } = doc;
  const height = Math.ceil(Math.max(body.getBoundingClientRect().height, body.scrollHeight * scale)) + bar;
  root.style.overflowY = height > TALLEST ? "auto" : "";
  return Math.min(TALLEST, height);
}

/** Keeps the frame as tall as its mail, also when pictures arrive or the window changes. Returns how to stop. */
export function followSize(frame: HTMLIFrameElement, doc: Document): () => void {
  let height = -1;
  let steps = 0;
  let since = 0;
  let turn = 0;
  const resize = (next: number) => {
    height = next;
    frame.style.height = `${next}px`;
  };
  const measure = () => {
    const next = fit(frame, doc);
    if (next === height) return;
    resize(next);
    const now = performance.now();
    if (now - since > 1000) {
      since = now;
      steps = 0;
    }
    steps += 1;
    if (steps <= STEPS) return;
    steps = 0;
    // Pictures and the window change the height from outside. That may go on for as long as it takes.
    if (fit(frame, doc) === next) return;
    // The mail got this height and wants another one again. The two would push each other forever,
    // so it gets the height that it has in a frame like this window, and scrolls by itself from now on.
    observer.disconnect();
    frame.style.height = `${window.innerHeight}px`;
    resize(fit(frame, doc));
    doc.documentElement.style.overflowY = "auto";
  };
  const observer = new ResizeObserver(() => {
    cancelAnimationFrame(turn);
    turn = requestAnimationFrame(measure);
  });
  observer.observe(doc.body);
  observer.observe(frame);
  measure();
  return () => {
    observer.disconnect();
    cancelAnimationFrame(turn);
  };
}
