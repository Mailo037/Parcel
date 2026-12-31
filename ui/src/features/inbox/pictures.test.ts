import { afterEach, describe, expect, it } from "vitest";
import type { Mail } from "$lib/api";
import { setPrefs } from "$lib/state/prefs.svelte";
import { looks, picturesOn } from "./looks.svelte";

const mail = (id: number, folder: string) => ({ id, folder }) as unknown as Mail;

describe("pictures from the web", () => {
  afterEach(() => {
    setPrefs({ pictures: false });
    looks.pictures.clear();
  });

  it("wait for a click unless the setting says otherwise", () => {
    expect(picturesOn(mail(1, "inbox"))).toBe(false);
    looks.pictures.add(1);
    expect(picturesOn(mail(1, "inbox"))).toBe(true);
  });

  it("load by themselves when asked to, but never in spam", () => {
    setPrefs({ pictures: true });
    expect(picturesOn(mail(2, "inbox"))).toBe(true);
    expect(picturesOn(mail(2, "archive"))).toBe(true);
    expect(picturesOn(mail(3, "spam"))).toBe(false);
    looks.pictures.add(3);
    expect(picturesOn(mail(3, "spam"))).toBe(true);
  });
});
