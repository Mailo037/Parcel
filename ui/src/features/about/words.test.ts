import { describe, expect, it } from "vitest";
import { notes } from "./words";

describe("notes of a release", () => {
  it("shows Markdown as plain text", () => {
    const markdown = "### New\n\n- **Faster** search\n* Links to [the docs](https://x.example)\n\n\n\nFixed `code` in mail";
    expect(notes(markdown)).toBe("New\n\n• Faster search\n• Links to the docs\n\nFixed code in mail");
  });
});
