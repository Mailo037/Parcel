import { expect, it } from "vitest";
import { recast } from "./recast";

it("lets things move again when the change fails", () => {
  const fails = () =>
    recast(() => {
      expect(document.documentElement.dataset.recast).toBe("");
      throw new Error("no");
    });
  expect(fails).toThrow("no");
  expect(document.documentElement.dataset.recast).toBeUndefined();
});
