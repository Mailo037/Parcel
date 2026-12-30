import type { ApiError, ErrorCode, Event, MailFile } from "./types.gen";

export type Platform = "windows" | "macos" | "linux" | "android" | "web";

/** The way from the interface to a mail engine: inside the native app, on a server, or a pretended one. */
export interface Bridge {
  platform: Platform;
  call(method: string, params: unknown): Promise<unknown>;
  /** Returns a function that stops listening. */
  listen(listener: (event: Event) => void): () => void;
  /** Opens a web page outside of Parcel. */
  openLink(url: string): Promise<void>;
  /** Saves a file from a mail where downloads go. */
  saveFile(mail: number, file: MailFile): Promise<void>;
  /** The interface is drawn in this theme. The app shows its window only now, so that nobody sees an empty one. */
  drawn?(theme: "light" | "dark"): void;
  /** Only for windows that Parcel draws itself. */
  window?: {
    minimize(): void;
    toggleMaximize(): void;
    close(): void;
    /** Tells now and after every change whether the window fills the screen. Returns a function that stops it. */
    watchMaximized?(listener: (maximized: boolean) => void): () => void;
  };
}

/** A failed call. `code` has a sentence for the person under `error.<code>`. */
export class CallError extends Error {
  readonly code: ErrorCode;
  readonly detail: string | undefined;

  constructor(error: ApiError) {
    super(error.detail ? `${error.code}: ${error.detail}` : error.code);
    this.name = "CallError";
    this.code = error.code;
    this.detail = error.detail;
  }

  static from(value: unknown): CallError {
    if (value instanceof CallError) return value;
    if (typeof value === "object" && value !== null && "code" in value && typeof value.code === "string")
      return new CallError(value as ApiError);
    return new CallError({ code: "internal", detail: String(value) });
  }
}
