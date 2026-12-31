import type { Component } from "svelte";
import type { Key } from "$lib/i18n";

/** A page that opens from another page, such as the one mailbox that somebody picked from the list. */
export interface InnerPage {
  name: Key;
  Body: Component;
}

/** Where somebody is in the settings. The desktop shows it in one window, the phone in pages that slide in. */
class Settings {
  open = $state(false);
  /** The page on screen. Without one the phone lists all pages, and the desktop takes the first. */
  page = $state<string | null>(null);
  inner = $state.raw<InnerPage | null>(null);
  /** How deep the visit began: 0 is the list, 1 a page, 2 an inner page. Back leads out from there. */
  entry = $state(0);
  /** Every visit begins with fresh pages, so nothing that was typed the last time is left. */
  visit = $state(0);

  /** Opens the settings, or goes to another page while they are open. */
  show(page: string | null = null, inner: InnerPage | null = null): void {
    const depth = inner ? 2 : page ? 1 : 0;
    this.entry = this.open ? Math.min(this.entry, depth) : depth;
    if (!this.open) this.visit += 1;
    this.page = page;
    this.inner = inner;
    this.open = true;
  }

  back(): void {
    const depth = this.inner ? 2 : this.page ? 1 : 0;
    if (depth <= this.entry) this.close();
    else if (this.inner) this.inner = null;
    else this.page = null;
  }

  /** What was open stays until it is out of sight. */
  close(): void {
    this.open = false;
  }
}

export const settings = new Settings();
