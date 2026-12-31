import { listMail } from "$features/inbox/api";

/** When the next mail of each mailbox comes back. The line below the title says it, also while another folder is open. */
class Next {
  #times = $state.raw<ReadonlyMap<string, number>>(new Map());
  #turn = 0;

  of(account: string | null): number | undefined {
    if (account !== null) return this.#times.get(account);
    return this.#times.size > 0 ? Math.min(...this.#times.values()) : undefined;
  }

  /** Asks for the first mail of these mailboxes. Without an answer the old times stay. */
  async look(accounts: string[]): Promise<void> {
    const turn = ++this.#turn;
    const first = (account: string) => listMail({ view: "snoozed", account, unread_only: false, limit: 1 });
    const pages = await Promise.all(accounts.map(first)).catch(() => null);
    if (!pages || turn !== this.#turn) return;
    this.#times = new Map(pages.flatMap(({ mails }) => mails.map(({ account, snoozed }) => [account, snoozed ?? 0] as const)));
  }
}

export const next = new Next();
