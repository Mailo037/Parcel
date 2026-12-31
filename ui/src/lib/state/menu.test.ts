import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { holds, menu, type MenuGroups } from "./menu.svelte";

const groups = (text: string): MenuGroups => [[{ text, icon: "bin", act: () => {} }]];
const shown = () => (menu.open ? menu.groups[0]![0]!.text : null);

describe("the menu of an element", () => {
  const stop: (() => void)[] = [];
  const at = (id: string) => document.getElementById(id)!;
  const send = (id: string, type: string, pointerType: string) => {
    const event = new MouseEvent(type, { bubbles: true, cancelable: true, clientX: 5, clientY: 5 });
    Object.defineProperty(event, "pointerType", { value: pointerType });
    at(id).dispatchEvent(event);
    return event;
  };
  const press = (id: string) => {
    send(id, "pointerdown", "touch");
    vi.advanceTimersByTime(600);
    send(id, "pointerup", "touch");
  };

  beforeEach(() => {
    vi.useFakeTimers();
    document.body.innerHTML = `<div id="mail"><b id="head">Head</b><button id="file"><b id="name">plan.pdf</b></button>
      <div data-selectable><p id="text">Some text with <a id="link" href="https://x.example">a link</a></p></div></div>`;
    for (const id of ["mail", "file"]) stop.push(holds(() => groups(id))(at(id)) as () => void);
  });
  afterEach(() => {
    getSelection()!.removeAllRanges();
    menu.close();
    stop.splice(0).forEach((end) => end());
    vi.useRealTimers();
  });

  it("belongs to the inner one of two, for a finger and for the mouse", () => {
    press("name");
    expect(shown()).toBe("file");
    press("head");
    expect(shown()).toBe("mail");
    menu.close();
    send("name", "pointerdown", "mouse");
    expect(send("name", "contextmenu", "mouse").defaultPrevented).toBe(true);
    expect(shown()).toBe("file");
  });

  it("keeps the click that ends a long press, but not a key", () => {
    const opened = vi.fn();
    at("mail").addEventListener("click", opened);
    const click = (detail: number) => at("head").dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, detail }));
    press("head");
    click(0);
    expect(opened).toHaveBeenCalledOnce();
    click(1);
    expect(opened).toHaveBeenCalledOnce();
  });

  it("leaves a finger on a text to the browser, which marks words", () => {
    press("text");
    expect(send("text", "contextmenu", "touch").defaultPrevented).toBe(false);
    expect(shown()).toBeNull();
  });

  it("leaves marked text and links to the browser, which can copy them", () => {
    expect(send("text", "contextmenu", "mouse").defaultPrevented).toBe(true);
    expect(shown()).toBe("mail");
    menu.close();
    expect(send("link", "contextmenu", "mouse").defaultPrevented).toBe(false);
    getSelection()!.selectAllChildren(at("text"));
    expect(send("text", "contextmenu", "mouse").defaultPrevented).toBe(false);
    expect(shown()).toBeNull();
    // Around the text it is still the menu of the mail.
    send("head", "contextmenu", "mouse");
    expect(shown()).toBe("mail");
  });

  it("gives a link its own menu, as long as it is not marked", () => {
    stop.push(
      holds(
        () => groups("link"),
        () => ["x.example"],
      )(at("link")) as () => void,
    );
    press("link");
    expect(shown()).toBe("link");
    expect(menu.head).toEqual(["x.example"]);
    menu.close();
    send("link", "pointerdown", "mouse");
    send("link", "contextmenu", "mouse");
    expect(shown()).toBe("link");
    menu.close();
    getSelection()!.selectAllChildren(at("text"));
    expect(send("link", "contextmenu", "mouse").defaultPrevented).toBe(false);
    expect(shown()).toBeNull();
  });
});
