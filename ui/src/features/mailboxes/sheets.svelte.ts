/** Which sheet of this feature is open. */
class MailboxSheets {
  adding = $state(false);
  provider = $state<string | undefined>();
  editing = $state<string | null>(null);

  add(provider?: string): void {
    this.provider = provider;
    this.adding = true;
  }

  edit(account: string): void {
    this.editing = account;
  }

  close(): void {
    this.adding = false;
    this.editing = null;
  }
}

export const sheets = new MailboxSheets();
