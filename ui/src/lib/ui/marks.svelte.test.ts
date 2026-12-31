import { flushSync } from "svelte";
import { afterEach, expect, it, vi } from "vitest";
import { marked, puts } from "./marks.svelte";

let resized: () => void;
let end: (() => void)[] = [];
vi.stubGlobal(
  "ResizeObserver",
  class {
    constructor(told: () => void) {
      resized = told;
    }
    observe() {}
    disconnect() {}
  },
);
afterEach(() => {
  end.splice(0).forEach((stop) => stop());
  vi.restoreAllMocks();
});

const edge = (mark: HTMLElement) => ["--ml", "--mr", "--mt", "--mb"].map((name) => mark.style.getPropertyValue(name));

it("knows which edge goes ahead, and takes a calmer spring for a longer way", () => {
  const mark = document.createElement("span");
  puts(mark, { left: 0, right: 80, top: 0, bottom: 40 });
  puts(mark, { left: 100, right: 180, top: 0, bottom: 40 });
  expect([mark.dataset.goes, mark.style.getPropertyValue("--by")]).toEqual(["on", "var(--bounce)"]);
  expect(edge(mark)).toEqual(["100px", "180px", "0px", "40px"]);
  puts(mark, { left: 100, right: 180, top: 300, bottom: 340 });
  expect([mark.dataset.goes, mark.style.getPropertyValue("--by")]).toEqual(["on", "var(--spring)"]);
  puts(mark, { left: 0, right: 80, top: -600, bottom: -560 });
  expect([mark.dataset.goes, mark.style.getPropertyValue("--by")]).toEqual(["back", "var(--glide)"]);
});

it("glides to what is on, and is there at once when only the layout changes", () => {
  document.body.innerHTML = `<nav><span class="spot"></span><button data-on="true">A</button><button>B</button></nav>`;
  const box = document.body.firstElementChild as HTMLElement;
  const [mark, ...buttons] = box.children as unknown as HTMLElement[];
  let wide = 50;
  let start = 0;
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(() => wide);
  vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(20);
  vi.spyOn(HTMLElement.prototype, "offsetParent", "get").mockReturnValue(box);
  vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockReturnValue(0);
  vi.spyOn(HTMLElement.prototype, "offsetLeft", "get").mockImplementation(function (this: HTMLElement) {
    return start + buttons.indexOf(this) * wide;
  });
  const steps: string[] = [];
  const ends: Record<string, string | null> = {};
  vi.spyOn(mark!.style, "setProperty").mockImplementation(function (this: CSSStyleDeclaration, name, value) {
    if (name === "--ml") steps.push(`${mark!.dataset.still === "true" ? "at once" : "glides"} ${value}`);
    if (name === "--from" || name === "--end") ends[name] = value;
  });

  let on = $state(0);
  end.push(
    $effect.root(() => {
      end.push(marked(() => on)(box) as () => void);
    }),
  );
  flushSync();
  expect(steps).toEqual(["at once 0px"]);
  expect(mark!.dataset.show).toBe("true");
  // It never swings over the ends of the row.
  expect(ends).toEqual({ "--from": "0px", "--end": "100px" });

  buttons[0]!.dataset.on = "false";
  buttons[1]!.dataset.on = "true";
  on = 1;
  flushSync();
  start = 10;
  resized();
  // Nothing has changed.
  resized();
  expect(steps).toEqual(["at once 0px", "glides 50px", "at once 60px"]);

  // The box is hidden. When it comes back, the mark is simply there.
  wide = 0;
  resized();
  expect(mark!.dataset.show).toBe("false");
  wide = 50;
  buttons[1]!.dataset.on = "false";
  buttons[0]!.dataset.on = "true";
  on = 0;
  flushSync();
  expect(steps.at(-1)).toBe("at once 10px");
});
