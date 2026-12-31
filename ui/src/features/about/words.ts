/** Where the code of Parcel lives. */
export const SOURCE = "https://github.com/Mailo037/Parcel";

/**
 * The notes of a release come from the changelog, in Markdown. They are shown as plain text: lists keep their dots,
 * headings and marks for bold or code go.
 */
export const notes = (markdown: string): string =>
  markdown
    .replace(/^#{1,6}\s+/gm, "")
    .replace(/^[ \t]*[-*+][ \t]+/gm, "• ")
    .replace(/\*\*(.+?)\*\*|__(.+?)__|`([^`]+)`/g, (_, a?: string, b?: string, c?: string) => a ?? b ?? c ?? "")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
