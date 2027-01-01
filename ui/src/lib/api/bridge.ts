import type { ApiError, ErrorCode, Event, MailFile } from "./types.gen";

export type Platform = "windows" | "macos" | "linux" | "android" | "ios" | "web";

/** The way from the interface to a mail engine: inside the native app, on a server, or a pretended one. */
export interface Bridge {
  platform: Platform;
  call(method: string, params: unknown): Promise<unknown>;
  /** Returns a function that stops listening. */
  listen(listener: (event: Event) => void): () => void;
  /** Opens a web page outside of Parcel. */
  openLink(url: string): Promise<void>;
  /** Opens the sign-in page of a provider inside of Parcel. Only iOS needs it, because it stops Parcel behind a browser. */
  openSignIn?: (url: string) => Promise<void>;
  /** Saves a file from a mail where downloads go. Answers false when the person closed the sheet of iOS that asks for a place. */
  saveFile(mail: number, file: MailFile): Promise<boolean>;
  /** What a file from a mail holds, to look at it inside Parcel. Its type is the one the mail gives it. */
  readFile(mail: number, file: MailFile): Promise<Blob>;
  /** Opens a PDF of a mail in the app of the system for it. Only the apps can, not the website. */
  openFile?: (mail: number, file: MailFile) => Promise<void>;
  /** Saves content that the interface holds where downloads go, such as a file of a mail that is being written. Answers like `saveFile`. */
  saveData(name: string, data: Blob): Promise<boolean>;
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
  /**
   * Installs the new version that the engine fetched, only in the apps. Windows and an AppImage on Linux end Parcel
   * for it and start it again. macOS ends it and opens the disk image. Android asks first. iOS opens the share sheet,
   * so that a sideload tool can install the IPA. Answers false when Android first wants Parcel to be allowed to install apps.
   */
  installUpdate?(): Promise<boolean>;
  /** Only inside the Android or iOS app. */
  phone?: Phone;
}

/** How far the bars and camera holes of a phone reach into the page, in pixels. */
export interface Edges {
  top: number;
  right: number;
  bottom: number;
  left: number;
}

/** What Android allows Parcel to do. `ask` means that the question of Android can still be shown. */
export interface Allowed {
  notifications: "on" | "off" | "ask";
  /** Planned mail goes out and snoozed mail comes back on the minute. Otherwise both may be up to an hour late. */
  onTime: boolean;
}

/**
 * What a touch of the phone says: a `tap` on a button, a `tick` from one step to the next, a `snap` when letting go
 * would do something now and a `release` when it no longer would, a `hold` that opens a menu, a switch turned `on` or
 * `off`, something `done`, something `wrong`.
 */
export type Feel = "tap" | "tick" | "snap" | "release" | "hold" | "on" | "off" | "done" | "wrong";

/** What the interface needs from a phone. */
export interface Phone {
  /** The back button calls this. With null it does what Android wants, which is to leave Parcel. */
  onBack(act: (() => void) | null): void;
  /** Calls the listener once before it returns, and after every change. */
  onEdges(listener: (edges: Edges) => void): Promise<void>;
  /** Dark or light symbols in the bars, and the theme for the next start. */
  bars(look: { darkTop: boolean; darkBottom: boolean; theme: "system" | "light" | "dark" }): void;
  /** `secret` keeps the text out of the preview. Answers whether Android itself tells the person that something was copied. */
  copy(text: string, secret: boolean): Promise<boolean>;
  /** A short touch of the phone. Android chooses its strength and leaves it out when the person turned touch feedback off. */
  feel(kind: Feel): void;
  /** The first picture is drawn. Until then Android shows the icon of Parcel. */
  ready(): void;
  /** Text for the moments when the interface is not there. */
  words(
    words: Record<
      "newMail" | "copyCode" | "copied" | "lockedTitle" | "lockedText" | "tryAgain" | "startOver" | "inbox" | "write" | "allRead",
      string
    >,
  ): void;
  /** Somebody tapped the notification of a mail or a mail in a widget, maybe before Parcel had even started. */
  onTapped(listener: (mail: number) => void): void;
  /** Somebody tapped the button of a widget that writes a new mail, maybe before Parcel had even started. */
  onWrite(listener: () => void): void;
  /** Somebody copied the code of a mail from its notification. */
  onCopied(listener: (mail: number) => void): void;
  allowed(): Promise<Allowed>;
  askNotifications(): Promise<Allowed>;
  /**
   * Newer versions of Android ask the person before an app may reach the home network. Call it before the first
   * connection to servers that somebody typed, and without any when a mailbox of that kind has no connection.
   * It only asks when one of them, or one from before, really is at home.
   */
  allowServers(hosts: string[]): Promise<void>;
  /** Opens the page of Android for it. */
  openSettings(page: "notifications" | "on_time"): void;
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
