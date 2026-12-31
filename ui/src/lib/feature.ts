import type { Component } from "svelte";
import type { Account, Mail, MailFile, MailRow, Person } from "$lib/api";
import type { Key } from "$lib/i18n";
import type { MenuItem } from "$lib/state/menu.svelte";
import type { IconName } from "$lib/ui/icons";

/**
 * A part of Parcel that can be added or removed as a whole. It lives in `ui/src/features/<id>`
 * and is listed in `ui/src/features/index.ts`. The frame of the app only knows this description.
 */
export interface Feature {
  id: string;
  /** Runs once after the mail engine is connected. */
  start?: () => void | Promise<void>;
  /** Asked before anything starts. A page that it returns, such as a login, comes first. */
  gate?: () => Promise<Gate | null>;
  folders?: Folder[];
  /** The one main button: "Write" in the sidebar and beside the tab bar. */
  main?: MainAction;
  /** Pages of the phone with their own tab. */
  pages?: Page[];
  /** Buttons at the end of the sidebar and of the folder sheet, such as the settings. */
  extras?: Extra[];
  /** What this feature can do with a mail, such as snoozing it. It shows wherever something can be done with mail. */
  mailActions?: MailAction[];
  /** Entries for the menu of a mail. They come before the ones of the inbox. */
  mailMenu?: (mail: MailRow) => MenuItem[];
  /** Something small to use right in the row of a mail, such as a code to copy. It takes the place of the first words. */
  RowExtra?: Component<{ mail: MailRow }>;
  /** Comes before the text of an open mail. */
  MailTop?: Component<{ mail: MailRow }>;
  /** Entries for the menu of a mailbox. */
  accountMenu?: (account: Account) => MenuItem[];
  /** Entries for the menu of a person in the head of an open mail, such as "Write to this address". */
  personMenu?: (person: Person) => MenuItem[];
  /** Entries for the menu of a file in a mail. */
  fileMenu?: (mail: Mail, file: MailFile) => MenuItem[];
  /** Takes over the click on a mail in a list, for example to go on with a draft. True when it did. */
  openMail?: (mail: MailRow) => boolean;
  /** Big buttons below an open mail, such as "Reply". */
  MailFooter?: Component<{ mail: MailRow }>;
  /** Sits in the middle of the desktop title bar, such as the search field. */
  TopBar?: Component;
  /** Sits in the head of the phone's list, beside the filter. While a search is open, its field takes the whole row. */
  PhoneHead?: Component;
  /** Stands on the head of the phone's list below the mailboxes, such as the search bar. It is one element, and a swipe up puts it away like them. */
  PhoneAbove?: Component;
  /** Sheets, menus and pages that lie on top. Always mounted, they open and close themselves. */
  Layers?: Component;
  /** Pages of this feature in the settings. */
  settings?: SettingsPage[];
  /** Shortcuts of the desktop. They are off while somebody types or a sheet is open. */
  keys?: Record<string, () => void>;
}

/** Parcel starts when the page calls `onpass`. */
export type Gate = Component<{ onpass: () => void }>;

export interface Folder {
  id: string;
  name: Key;
  icon: IconName;
  /** Position in the sidebar. Inbox is 10, bin is 100. */
  order: number;
  /** Has a tab on the phone. */
  tab?: boolean;
  /** Number beside the name. */
  count?: (account: string | null) => number;
  /** A folder without use right now is left out, for example an empty spam folder. */
  hidden?: (account: string | null) => boolean;
  empty: Key;
  menu?: (account: string | null) => MenuItem[][];
  /** The list. Left out, the inbox feature shows mail from `mail.list`. */
  List?: Component;
  /** What the phone writes below the title, for example "Next leaves today, 14:00". */
  status?: (account: string | null) => string;
}

/**
 * Something that can be done with a mail or with several at once. From this one description come the entry in the menu,
 * the button above an open mail, the button in the bar for several mails, the choice for pulling a row aside, and the key.
 */
export interface MailAction {
  id: string;
  icon: IconName;
  /** For exactly these mails, for example "Snooze" or "Snooze longer". Without any it is the name in the settings. */
  name: (mails: readonly MailRow[]) => string;
  /** False where it makes no sense, for example for own mail. */
  fits: (mail: MailRow) => boolean;
  /** `from` is the button that was pressed. Without one, what opens stands where there is room. */
  act: (mails: readonly MailRow[], from: HTMLElement | null) => void;
  /** Shortcut of the desktop, a small letter. */
  key?: string;
}

export interface MainAction {
  name: Key;
  icon: IconName;
  act: () => void;
}

export interface Page {
  id: string;
  name: Key;
  icon: IconName;
  order: number;
  Body: Component;
}

/**
 * A page of the settings. Every subject has a page of its own, so none of them grows long.
 * Its parts are `SettingsPart`, and a line that changes one thing is a `SettingRow`.
 */
export interface SettingsPage {
  id: string;
  name: Key;
  icon: IconName;
  /** Position in the list of pages. The appearance is 10, the security 90. */
  order: number;
  /** What is chosen right now. The phone shows it in the list of pages. */
  value?: () => string;
  /** A page without use on this device is left out. */
  hidden?: () => boolean;
  /** The names of what stands on the page, in the language on screen, so that the search of the settings finds them. */
  finds?: () => string[];
  /** A part of the page stays in place, so it brings its own scroll area. */
  own?: boolean;
  Body: Component;
}

export interface Extra {
  id: string;
  name: Key;
  icon: IconName;
  act: () => void;
}
