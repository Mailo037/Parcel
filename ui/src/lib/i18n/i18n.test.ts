import { afterEach, describe, expect, it } from "vitest";
import { dayName, fileSize } from "./format";
import { match, setLanguage } from "./language.svelte";
import { t } from "./translate.svelte";

const known = ["en", "de", "pt-BR", "pt-PT", "zh-Hans", "zh-Hant", "ar"];

describe("finding the language", () => {
  it.each([
    [["de-AT", "en"], "de"],
    [["zh-TW"], "zh-Hant"],
    [["zh-CN"], "zh-Hans"],
    [["pt"], "pt-BR"],
    [["pt-PT"], "pt-PT"],
    [["xx", "ar-EG"], "ar"],
    [["nonsense tag", "fr"], "en"],
    [[], "en"],
  ])("%j becomes %s", (wanted, code) => expect(match(wanted, known)).toBe(code));
});

describe("texts", () => {
  afterEach(() => setLanguage("en"));

  it("fills in values and picks the plural form", () => {
    expect(t("list.to", { name: "Jonas" })).toBe("To Jonas");
    expect(t("list.mails", { n: 1 })).toBe("1 mail");
    expect(t("list.mails", { n: 1200 })).toBe("1,200 mails");
  });

  it("names days and sizes", () => {
    const now = new Date(2026, 11, 30, 12).getTime();
    expect(dayName(new Date(2026, 11, 29, 23, 59), now)).toBe("Yesterday");
    expect(dayName(new Date(2026, 11, 27), now)).toBe("Sun, Dec 27");
    expect(fileSize(2_400_000)).toBe("2.4 MB");
    expect(fileSize(0)).toBe("0 byte");
  });
});
