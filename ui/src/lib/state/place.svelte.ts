/** Where the person is: which folder, which mailbox, and on the phone which page. */
class Place {
  /** Id of a folder that a feature registered. */
  folder = $state("inbox");
  /** One mailbox, or null for all of them. */
  account = $state<string | null>(null);
  /** Page of the phone: the mail list, or the page of a feature. */
  page = $state("mail");

  go(folder: string): void {
    this.folder = folder;
    this.page = "mail";
  }

  only(account: string | null): void {
    this.account = account;
  }
}

export const place = new Place();
