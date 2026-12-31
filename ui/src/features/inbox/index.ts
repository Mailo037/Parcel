import "./inbox.css";
import type { MailRow, View } from "$lib/api";
import type { Feature, Folder } from "$lib/feature";
import { t } from "$lib/i18n";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import type { MenuItem } from "$lib/state/menu.svelte";
import { prefs } from "$lib/state/prefs.svelte";
import { screen } from "$lib/state/screen.svelte";
import { actionKeys } from "./actions";
import { emptyView, markMail, readAll } from "./api";
import { box } from "./box.svelte";
import InboxLoader from "./InboxLoader.svelte";
import { archiveOrReturn } from "./menu";
import { tellRefusals } from "./refused";
import PicturesPage from "./PicturesPage.svelte";
import SwipePage from "./SwipePage.svelte";
import { swipeChoice } from "./swipes";
import UnreadFilter from "./UnreadFilter.svelte";

const allRead = (view: View, account: string | null): MenuItem => ({
  text: t("folder.read_all"),
  icon: "mailopen",
  act: () => {
    void readAll(view, account ?? undefined)
      .then((ids) => {
        void box.reload();
        notices.say(t("folder.all_read"), ids.length > 0 ? () => void markMail(ids, { unread: true }).then(() => box.reload()) : null);
      })
      .catch((error: unknown) => notices.fail(error));
  },
});

const look = (account: string | null): MenuItem => ({
  text: t("list.refresh"),
  icon: "refresh",
  act: () => void box.refresh(account),
});

const clearOut = (view: "bin" | "spam", account: string | null): MenuItem => ({
  text: view === "bin" ? t("folder.empty_bin") : t("folder.empty_spam"),
  icon: "bin",
  danger: true,
  act: () =>
    notices.ask({
      title: view === "bin" ? t("folder.empty_bin_title") : t("folder.empty_spam_title"),
      text: t("folder.empty_text"),
      yes: t("common.delete"),
      act: () => {
        void emptyView(view, account ?? undefined)
          .then(() => box.reload())
          .catch((error: unknown) => notices.fail(error));
      },
    }),
});

function status(view: View, account: string | null): string {
  const unread = mailboxes.unread(view, account);
  if (view === "inbox") return unread > 0 ? t("list.unread", { n: unread }) : t("empty.unread");
  return t("list.mails", { n: mailboxes.total(view, account) });
}

const aimed = (act: (mail: MailRow) => void): void => {
  if (box.aimed) act(box.aimed);
};

const entry = (id: View, order: number, more: Partial<Folder> & Pick<Folder, "icon">): Folder => ({
  id,
  order,
  name: `folder.${id}`,
  empty: `empty.${id}`,
  status: (account) => status(id, account),
  menu: (account) => [[allRead(id, account)]],
  ...more,
});

export const inbox: Feature = {
  id: "inbox",
  start: () => {
    box.start();
    tellRefusals();
  },
  Layers: InboxLoader,
  PhoneHead: UnreadFilter,
  settings: [
    {
      id: "pictures",
      name: "pictures.title",
      icon: "image",
      order: 30,
      value: () => t(prefs.pictures ? "pictures.on" : "pictures.off"),
      finds: () => [t("pictures.load")],
      Body: PicturesPage,
    },
    {
      id: "swipes",
      name: "swipe.title",
      icon: "archive",
      order: 40,
      value: () => [prefs.swipeRight, prefs.swipeLeft].map((choice) => swipeChoice(choice).text).join(", "),
      finds: () => [t("swipe.right"), t("swipe.left")],
      hidden: () => !screen.phone,
      Body: SwipePage,
    },
  ],
  folders: [
    entry("inbox", 10, {
      icon: "inbox",
      tab: true,
      count: (account) => mailboxes.unread("inbox", account),
      menu: (account) => [[look(account), allRead("inbox", account)]],
    }),
    entry("starred", 20, { icon: "star" }),
    entry("drafts", 50, { icon: "draft", count: (account) => mailboxes.total("drafts", account), menu: undefined }),
    entry("sent", 60, { icon: "send", menu: undefined }),
    entry("archive", 70, { icon: "archive" }),
    entry("spam", 90, {
      icon: "spam",
      hidden: (account) => mailboxes.total("spam", account) === 0,
      menu: (account) => [[allRead("spam", account)], [clearOut("spam", account)]],
    }),
    entry("bin", 100, { icon: "bin", menu: (account) => [[clearOut("bin", account)]] }),
  ],
  get keys() {
    return {
      j: () => box.step(1),
      k: () => box.step(-1),
      e: () => aimed((mail) => void archiveOrReturn(mail)),
      s: () => aimed((mail) => void box.mark([mail], { starred: !mail.starred })),
      u: () => aimed((mail) => void box.mark([mail], { unread: !mail.unread })),
      Delete: () => aimed((mail) => box.remove(mail)),
      ...actionKeys(),
    };
  },
};
