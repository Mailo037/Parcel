import { describe, expect, it } from "vitest";
import { findLanguages, flagOf } from "./languages";

const all = [
  { code: "ar", name: "العربية" },
  { code: "de", name: "Deutsch" },
  { code: "pt-BR", name: "Português (Brasil)" },
  { code: "tr", name: "Türkçe" },
  { code: "zh-Hant", name: "繁體中文" },
];
const find = (words: string, language = "en") => findLanguages(all, words, language).map((entry) => entry.code);

describe("searching a language", () => {
  it("shows all of them without words", () => expect(find("  ")).toHaveLength(5));
  it("finds the own name with and without accents", () => {
    expect(find("turkce")).toEqual(["tr"]);
    expect(find("Portugues bra")).toEqual(["pt-BR"]);
    expect(find("中文")).toEqual(["zh-Hant"]);
  });
  it("finds the name in the language on screen, in English and the code", () => {
    expect(find("arabisch", "de")).toEqual(["ar"]);
    expect(find("german", "tr")).toEqual(["de"]);
    expect(find("zh")).toEqual(["zh-Hant"]);
    expect(find("klingon")).toEqual([]);
  });
});

describe("the flag of a language", () => {
  it("is the one of its country", () => {
    expect(flagOf("de")).toBe("🇩🇪");
    expect(flagOf("pt-BR")).toBe("🇧🇷");
    expect(flagOf("pt-PT")).toBe("🇵🇹");
    expect(flagOf("zh-Hant")).toBe("🇹🇼");
    expect(flagOf("nb")).toBe("🇳🇴");
  });
  it("is empty for a code without a country", () => expect(flagOf("not a code")).toBe(""));
});
