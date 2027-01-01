import { flushSync, mount, unmount } from "svelte";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Mail, Person } from "$lib/api";

const box = vi.hoisted(() => ({ mail: null as unknown, selected: 0 as number | null, ready: true, rows: [], reading: true }));
vi.mock("./box.svelte", () => ({ box }));
vi.mock("$features", () => ({ features: [] }));

const people = (count: number): Person[] =>
  Array.from({ length: count }, (_, id) => ({ name: `Person ${id}`, address: `p${id}@x.example` }));
const mail = (change: Partial<Mail>): Mail => ({
  id: 1,
  account: "a",
  folder: "inbox",
  from: { name: "", address: "no-reply@notifications.x.example" },
  to: people(1),
  cc: [],
  bcc: [],
  reply_to: [],
  outgoing: false,
  subject: "Hello",
  snippet: "",
  date: 0,
  unread: false,
  starred: false,
  answered: false,
  has_files: false,
  files: [],
  body: { text: "Hi", remote_images: false },
  ...change,
});

describe.each(["Reader", "PhoneReader"])("the head of an open mail in %s", (name) => {
  let page: ReturnType<typeof mount> | undefined;

  beforeAll(() => {
    // What jsdom does not have.
    vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener: () => {} }));
    vi.stubGlobal(
      "ResizeObserver",
      class {
        observe() {}
        disconnect() {}
      },
    );
  });
  afterEach(() => page && unmount(page));

  async function open(change: Partial<Mail>) {
    box.mail = mail(change);
    box.selected = 1;
    const { default: Reader } = name === "Reader" ? await import("./Reader.svelte") : await import("./PhoneReader.svelte");
    page = mount(Reader, { target: document.body });
    flushSync();
    return document.querySelector<HTMLElement>(".paper")!;
  }

  it("names everybody who got it", async () => {
    const head = await open({ to: people(2), cc: [{ name: "The Boss", address: "boss@x.example" }] });
    for (const person of ["Person 0", "Person 1", "The Boss"]) expect(head.textContent).toContain(person);
    expect(head.querySelector("[aria-expanded]")).toBeNull();
  });

  it("opens the same menu for every person on a click", async () => {
    const { menu } = await import("$lib/state/menu.svelte");
    const head = await open({ to: people(2) });
    const persons = [...head.querySelectorAll<HTMLButtonElement>(".person")];
    expect(persons.map((person) => person.textContent!.trim().split(" ")[0])).toEqual([
      "no-reply@notifications.x.example",
      "Person",
      "Person",
    ]);
    persons[2]!.click();
    flushSync();
    expect([menu.open, menu.head]).toEqual([true, ["Person 1", "p1@x.example"]]);
    expect(menu.groups.flat().map((item) => item.text)).toEqual(["Copy address"]);
    menu.close();
  });

  it("folds a long list away until somebody asks for it", async () => {
    const head = await open({ to: people(80) });
    const [button, rest] = [head.querySelector<HTMLElement>("[aria-expanded]")!, head.querySelector<HTMLElement>(".unf")!];
    expect(button.textContent).toBe("77 more");
    expect([rest.dataset.open, rest.inert, button.getAttribute("aria-expanded")]).toEqual(["false", true, "false"]);
    expect(rest.textContent).toContain("Person 79");
    expect(rest.textContent).not.toMatch(/Person 2\b/);
    button.click();
    flushSync();
    expect([rest.dataset.open, rest.inert, button.getAttribute("aria-expanded")]).toEqual(["true", false, "true"]);
  });

  it("writes an address from left to right and lets it break behind the @", async () => {
    const address = (await open({})).querySelector<HTMLElement>(".addr")!;
    expect(address.dir).toBe("ltr");
    expect([...address.children].map((part) => part.textContent)).toEqual(["no-reply@", "notifications.x.example"]);
    expect(address.textContent).toBe("no-reply@notifications.x.example");
  });

  it("can be scrolled with the keyboard", async () => {
    await open({});
    const letter = document.querySelector<HTMLElement>(".scroll")!;
    letter.focus();
    expect(document.activeElement).toBe(letter);
  });

  it("finds the direction of every paragraph, and reads one without letters from left to right", async () => {
    await open({ body: { text: "Hello\n\nשלום https://x.example\n\n12:30\n\n> ציטוט", remote_images: false } });
    expect([...document.querySelectorAll(".plain p")].map((line) => (line as HTMLElement).dir)).toEqual(["ltr", "rtl", "ltr", "rtl"]);
  });
});

it("gives its room to the list while no mail is open, but not while another list loads", async () => {
  vi.stubGlobal("matchMedia", () => ({ matches: false, addEventListener: () => {} }));
  const { default: Reader } = await import("./Reader.svelte");
  const away = (state: { selected: number | null; ready: boolean }) => {
    Object.assign(box, { mail: null, ...state });
    const page = mount(Reader, { target: document.body });
    flushSync();
    const { dataset } = document.querySelector<HTMLElement>(".read")!;
    const answer = dataset.away;
    void unmount(page);
    return answer;
  };
  expect(away({ selected: null, ready: true })).toBe("true");
  expect(away({ selected: null, ready: false })).toBe("false");
  expect(away({ selected: 1, ready: true })).toBe("false");
});
