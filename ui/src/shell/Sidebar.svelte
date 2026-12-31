<script lang="ts">
  import { extras, main, shownFolders } from "$features";
  import { accountMenu, addMailbox, helpMailbox, inTrouble, troubleText } from "$features/mailboxes";
  import { number, t } from "$lib/i18n";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { place } from "$lib/state/place.svelte";
  import { sidebar } from "$lib/state/sidebar.svelte";
  import { tipped } from "$lib/state/tip.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { marked } from "$lib/ui/marks.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Stamp from "$lib/ui/Stamp.svelte";

  const label = (text: string) => tipped(() => (sidebar.open ? null : text));
  const shown = $derived(shownFolders(place.account));
  /** With one mailbox there is no choice between it and all of them. */
  const lone = $derived(mailboxes.all.length === 1);
</script>

<nav class="side" aria-label={t("nav.folders")}>
  {#if main}
    <button class="btn main write" aria-label={t(main.name)} onclick={main.act} {@attach label(t(main.name))}>
      <span class="nic"><Icon name={main.icon} /></span><span class="lab">{t(main.name)}</span>
    </button>
  {/if}
  <div class="scroll navs" {@attach fadeEdges}>
    <div class="navset" {@attach marked(() => place.folder)}>
      <span class="spot" aria-hidden="true"></span>
      {#each shown as folder (folder.id)}
        {const count = $derived(folder.count?.(place.account) ?? 0)}
        <button
          class="nav"
          data-on={place.folder === folder.id}
          aria-current={place.folder === folder.id ? "page" : undefined}
          aria-label={count > 0 ? `${t(folder.name)}, ${folder.status?.(place.account) ?? number(count)}` : t(folder.name)}
          onclick={() => place.go(folder.id)}
          {@attach label(t(folder.name))}
          {@attach holds(() => [
            [{ text: t("folder.open"), icon: "right", act: () => place.go(folder.id) }],
            ...(folder.menu?.(place.account) ?? []),
          ])}
        >
          <span class="nic"><Icon name={folder.icon} /></span><span class="lab">{t(folder.name)}</span>
          <span class="num" data-show={count > 0}>{count > 0 ? number(count) : ""}</span>
        </button>
      {/each}
    </div>

    <h2><span class="lab">{t("mailboxes.title")}</span></h2>
    <div class="navset" {@attach marked(() => place.account)}>
      <span class="spot" aria-hidden="true"></span>
      <!-- With one mailbox, all mail is its mail: it stands alone and is always the one that is on. -->
      {#if !lone}
        <button
          class="nav"
          data-on={place.account === null}
          aria-label={t("mailboxes.all")}
          onclick={() => place.only(null)}
          {@attach label(t("mailboxes.all"))}
        >
          <span class="nic"><Icon name="all" /></span><span class="lab">{t("mailboxes.all")}</span>
        </button>
      {/if}
      {#each mailboxes.all as account (account.id)}
        <div class="boxnav">
          <button
            class="nav"
            data-on={place.account === account.id || (lone && place.account === null)}
            aria-label={account.unread > 0 ? `${account.name}, ${t("list.unread", { n: account.unread })}` : account.name}
            onclick={() => place.only(lone || place.account === account.id ? null : account.id)}
            {@attach label(account.name)}
            {@attach holds(() => accountMenu(account))}
          >
            <span class="nic"><Stamp stamp={account.stamp} of={account} /></span><span class="lab">{account.name}</span>
            <span class="num" data-show={account.unread > 0 && !inTrouble(account)}>
              {account.unread > 0 ? number(account.unread) : ""}
            </span>
          </button>
          {#if inTrouble(account)}
            <button class="trouble" aria-label={troubleText(account)} title={troubleText(account)} onclick={() => helpMailbox(account)}>
              <Icon name="alert" />
            </button>
          {/if}
        </div>
      {/each}
    </div>
    <button class="nav" aria-label={t("mailboxes.add")} onclick={() => addMailbox()} {@attach label(t("mailboxes.add"))}>
      <span class="nic"><Icon name="plus" /></span><span class="lab">{t("mailboxes.add")}</span>
    </button>
  </div>
  {#each extras as extra (extra.id)}
    <button class="nav" aria-label={t(extra.name)} onclick={extra.act} {@attach label(t(extra.name))}>
      <span class="nic"><Icon name={extra.icon} /></span><span class="lab">{t(extra.name)}</span>
    </button>
  {/each}
</nav>
