import type { Attachment } from "svelte/attachments";

/**
 * A small copy of a picture, for an `<img>` above the icon of its file. It shows once it is drawn, and when
 * the picture cannot be read the icon stays. Without `load` there is nothing to read yet.
 */
export const preview =
  (load: (() => Promise<Blob>) | null): Attachment<HTMLImageElement> =>
  (img) => {
    if (!load) return;
    let url: string | undefined;
    let gone = false;
    img.onload = () => (img.dataset.shown = "true");
    load().then(
      (blob) => {
        if (gone) return;
        url = URL.createObjectURL(blob);
        img.src = url;
      },
      () => {},
    );
    return () => {
      gone = true;
      if (url) URL.revokeObjectURL(url);
    };
  };
