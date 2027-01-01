import { call, CallError, host, type Account, type View, type ViewCount } from "$lib/api";

/** The connected mailboxes and how much mail waits where. Shared by all features. */
class Mailboxes {
  all = $state.raw<Account[]>([]);
  /** False until the first answer, so that nobody sees "add a mailbox" by mistake. */
  loaded = $state(false);
  /** Why there is no first answer, for example because the mail engine did not start. */
  failed = $state.raw<CallError | null>(null);
  #counts = $state.raw<ViewCount[]>([]);

  get(id: string): Account | undefined {
    return this.all.find((account) => account.id === id);
  }

  unread(view: View, account: string | null = null): number {
    return this.#sum("unread", view, account);
  }

  total(view: View, account: string | null = null): number {
    return this.#sum("total", view, account);
  }

  /** Not one mail anywhere yet while a mailbox downloads: its first download, no short look for new mail. */
  firstDownload(account: string | null = null): boolean {
    const VIEWS: View[] = ["inbox", "snoozed", "sent", "archive", "drafts", "spam", "bin"];
    return (
      this.all.some((box) => box.state.kind === "syncing" && (!account || box.id === account)) &&
      VIEWS.every((view) => this.total(view, account) === 0)
    );
  }

  #sum(field: "unread" | "total", view: View, account: string | null): number {
    return this.#counts
      .filter((count) => count.view === view && (account === null || count.account === account))
      .reduce((sum, count) => sum + count[field], 0);
  }

  async refresh(): Promise<void> {
    try {
      this.all = await call<Account[]>("accounts.list");
    } catch (error) {
      if (!this.loaded) this.failed = CallError.from(error);
      throw error;
    }
    this.failed = null;
    this.loaded = true;
    await this.recount();
  }

  async recount(): Promise<void> {
    this.#counts = await call<ViewCount[]>("mail.counts");
  }

  /** Loads everything once and then follows the events of the mail engine. */
  async start(): Promise<void> {
    host().listen((event) => {
      if (event.kind === "accounts_changed") void this.refresh().catch(() => {});
      if (event.kind === "mail_changed") void this.recount().catch(() => {});
    });
    await this.refresh();
  }
}

export const mailboxes = new Mailboxes();
