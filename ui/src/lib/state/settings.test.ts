import { beforeEach, describe, expect, it } from "vitest";
import { settings, type InnerPage } from "./settings.svelte";

const inner = { name: "mailboxes.edit", Body: (() => {}) as never } satisfies InnerPage;
const at = () => (settings.open ? [settings.page, settings.inner?.name ?? null] : null);

describe("the way through the settings", () => {
  beforeEach(() => settings.close());

  it("leads back one page after the other", () => {
    settings.show();
    settings.show("mailboxes");
    settings.show("mailboxes", inner);
    settings.back();
    expect(at()).toEqual(["mailboxes", null]);
    settings.back();
    expect(at()).toEqual([null, null]);
    settings.back();
    expect(at()).toBeNull();
  });

  it("leaves from the page where somebody came in", () => {
    settings.show("mailboxes", inner);
    settings.back();
    expect(at()).toBeNull();
  });

  it("stays open after another page was picked in between", () => {
    settings.show("mailboxes", inner);
    settings.show("mailboxes");
    settings.show("mailboxes", inner);
    settings.back();
    expect(at()).toEqual(["mailboxes", null]);
    settings.back();
    expect(at()).toBeNull();
  });

  it("begins every visit with fresh pages", () => {
    settings.show("mailboxes");
    const { visit } = settings;
    settings.show("mailboxes", inner);
    expect(settings.visit).toBe(visit);
    settings.close();
    settings.show();
    expect(settings.visit).toBe(visit + 1);
    expect(at()).toEqual([null, null]);
  });
});
