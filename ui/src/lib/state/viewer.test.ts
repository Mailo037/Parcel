import { describe, expect, it } from "vitest";
import { sightOf, viewer } from "./viewer.svelte";

describe("viewer", () => {
  it("knows what Parcel can show itself", () => {
    expect(sightOf("image/jpeg", "a.jpg")).toBe("image");
    expect(sightOf("text/csv", "a.csv")).toBe("text");
    expect(sightOf("application/octet-stream", "notes.TXT")).toBe("text");
    expect(sightOf("application/pdf", "a.pdf")).toBeNull();
    expect(sightOf("application/x-msdownload", "a.txt")).toBeNull();
  });

  it("shows the beginning of a text and starts whole again", async () => {
    viewer.zoom.to(3);
    const save = async () => {};
    await viewer.show({ name: "a.txt", size: 2, sight: "text", load: async () => new Blob(["hi"]), save });
    expect([viewer.open, viewer.text, viewer.zoom.scale, viewer.zoom.moves]).toEqual([true, "hi", 1, false]);
    viewer.close();
    expect(viewer.open).toBe(false);
  });

  it("closes again when the file cannot be read", async () => {
    await viewer.show({ name: "a.png", size: 2, sight: "image", load: () => Promise.reject(new Error("gone")), save: async () => {} });
    expect(viewer.open).toBe(false);
  });
});
