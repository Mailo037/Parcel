/** Where the person is: which folder, which mailbox, and on the phone which page. */
class Place {
  #folder = $state("inbox");
  #account = $state<string | null>(null);
  #page = $state("mail");
  /** Which way the last step went: 1 further down or to the right, -1 back, 0 when there is no order. New things come from there. */
  way: -1 | 0 | 1 = 0;
  /** Along which line it went, on the phone. */
  axis: "x" | "y" = "x";
  /** The folder or the mailbox changed behind another page. What was there before must not show up any more. */
  unseen = $state(false);
  /** The order in which folders, pages and mailboxes stand on the screen. */
  order: { folders: () => string[]; pages: () => string[]; accounts: () => string[] } = {
    folders: () => [],
    pages: () => [],
    accounts: () => [],
  };

  /** Id of a folder that a feature registered. */
  get folder(): string {
    return this.#folder;
  }
  set folder(id: string) {
    if (id === this.#folder) return;
    this.unseen = this.#page !== "mail";
    if (!this.unseen) this.#turn(this.order.folders(), this.#folder, id);
    this.#folder = id;
  }

  /** One mailbox, or null for all of them. */
  get account(): string | null {
    return this.#account;
  }
  set account(id: string | null) {
    if (id === this.#account) return;
    this.unseen = this.#page !== "mail";
    this.#turn(["", ...this.order.accounts()], this.#account ?? "", id ?? "");
    this.#account = id;
  }

  /** Page of the phone: the mail list, or the page of a feature. */
  get page(): string {
    return this.#page;
  }
  set page(id: string) {
    this.#turn(["mail", ...this.order.pages()], this.#page, id);
    this.#page = id;
  }

  #turn(order: string[], from: string, to: string): void {
    if (from !== to) this.way = Math.sign(order.indexOf(to) - order.indexOf(from)) as -1 | 0 | 1;
  }

  /**
   * `axis` is the one along which the finger or the eye came: folders stand beside each other in the tab bar, below each
   * other in lists. `way` is only needed where the order does not say it, such as from the last folder on to the first.
   */
  go(folder: string, axis: "x" | "y" = "x", way?: 1 | -1): void {
    this.axis = axis;
    this.folder = folder;
    this.page = "mail";
    if (way) this.way = way;
  }

  only(account: string | null): void {
    this.axis = "x";
    this.account = account;
  }
}

export const place = new Place();
