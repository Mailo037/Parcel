import { expect, it, vi } from "vitest";

vi.hoisted(() => {
  window.matchMedia ??= (() => ({ matches: false, addEventListener: () => {} })) as unknown as typeof window.matchMedia;
});
const { linkHead, linkMenu, plainLink } = await import("./links");

it("says where a link goes, whatever the sender wrote into it", () => {
  expect(linkHead("https://x.example/a?b=1#c")).toEqual(["x.example", "/a?b=1#c"]);
  expect(linkHead("https://x.example")).toEqual(["x.example"]);
  expect(linkHead("https://bank.example%2Flogin@stranger.example:8080/")).toEqual(["stranger.example:8080"]);
  expect(linkHead("https://\u202e@stranger.example/elpmaxe.knab")[0]).toBe("stranger.example");
  expect(linkHead("https://x.example/\u202egnp.exe").join("")).not.toMatch(/\u202e/);
  expect(linkHead("https://b\u0430nk.example/")[0]).toMatch(/^xn--/);
  expect(linkHead("mailto:%E2%80%AEa@x.example?subject=Hi")).toEqual(["a@x.example"]);
  expect(linkHead("https://")).toEqual(["https://"]);
});

it("copies an address without the word before it, and never nothing", () => {
  expect(plainLink("mailto:a%2Bb@x.example?subject=Hi")).toBe("a+b@x.example");
  expect(plainLink("tel:+49123")).toBe("+49123");
  expect(plainLink("https://x.example/a")).toBe("https://x.example/a");
  expect(plainLink("mailto:?subject=Look")).toBe("mailto:?subject=Look");
  expect(plainLink("mailto:100%")).toBe("100%");
  expect(linkMenu("mailto:a@x.example")[0]![1]!.text).toBe("Copy address");
  expect(linkMenu("mailto:?subject=Look")[0]![1]!.text).toBe("Copy link");
});
