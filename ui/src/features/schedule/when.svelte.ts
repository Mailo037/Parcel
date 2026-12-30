/** The question when a mail should go out. */
export interface WhenQuestion {
  /** `send` comes from the window where a mail is written, `move` from a mail that is planned already. */
  mode: "send" | "move";
  /** The time that is set now. Null means right away. */
  at: number | null;
  /** The phone shows the switch "Remind me if nobody replies" here. Left out, there is no such switch. */
  remind?: boolean;
  /** Gets the chosen time, or null for right away, and the state of the switch. */
  answer: (at: number | null, remind: boolean) => void;
}

/** Asks for a time: a small window next to `anchor` on the desktop, a sheet from below on the phone. */
class When {
  question = $state.raw<WhenQuestion | null>(null);
  open = $state(false);
  anchor: HTMLElement | null = null;

  ask(anchor: HTMLElement | null, question: WhenQuestion): void {
    this.anchor = anchor;
    this.question = question;
    this.open = true;
  }

  close(): void {
    this.open = false;
  }
}

export const when = new When();
