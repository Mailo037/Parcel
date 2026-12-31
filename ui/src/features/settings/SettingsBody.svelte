<script lang="ts">
  import { features } from "$features";
  import { accountMenu, addMailbox, editMailbox, helpMailbox, inTrouble, troubleShort } from "$features/mailboxes";
  import { language, languages, t } from "$lib/i18n";
  import { chosenLanguage } from "$lib/i18n/language.svelte";
  import { mailboxes } from "$lib/state/mailboxes.svelte";
  import { holds } from "$lib/state/menu.svelte";
  import { prefs, setPrefs, type Density } from "$lib/state/prefs.svelte";
  import { screen } from "$lib/state/screen.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Segments from "$lib/ui/Segments.svelte";
  import SettingRow from "$lib/ui/SettingRow.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { settingsSheet } from "./sheet.svelte";

  const own = features.flatMap((feature) => feature.Settings ?? []);
  const name = $derived(languages.find((entry) => entry.code === language())?.name ?? language());

  /** On the desktop Compact also folds the sidebar, the same as the button above the list. */
  const useDensity = (density: Density) => setPrefs(screen.phone ? { density } : { density, sidebar: density === "spacious" });
</script>

<section class="setpart" data-part="general">
  <h3>{t("settings.general")}</h3>
  <SettingRow label={t("settings.language")}>
    <button class="btn" aria-haspopup="dialog" onclick={() => (settingsSheet.languages = true)}>
      <span>{chosenLanguage() ? name : t("settings.language_system")}</span><Icon name="right" />
    </button>
  </SettingRow>
  <SettingRow label={t("settings.theme")}>
    <Segments
      label={t("settings.theme")}
      value={prefs.theme}
      options={[
        { id: "system", name: t("settings.theme_system"), icon: "screen" },
        { id: "light", name: t("settings.theme_light"), icon: "sun" },
        { id: "dark", name: t("settings.theme_dark"), icon: "moon" },
      ]}
      onchange={(theme) => setPrefs({ theme })}
    />
  </SettingRow>
  <SettingRow label={t("view.name")}>
    <Segments
      label={t("view.name")}
      value={prefs.density}
      options={[
        { id: "spacious", name: t("view.spacious"), icon: "roomy" },
        { id: "compact", name: t("view.compact"), icon: "dense" },
      ]}
      onchange={useDensity}
    />
  </SettingRow>
  {#each own as Settings, index (index)}<Settings />{/each}
</section>

<section class="setpart" data-part="mailboxes">
  <h3>{t("settings.mailboxes")}</h3>
  {#each mailboxes.all as account (account.id)}
    <button
      class="boxrow"
      onclick={() => (inTrouble(account) ? helpMailbox(account) : editMailbox(account.id))}
      {@attach holds(() => accountMenu(account))}
    >
      <span class="pst"><Stamp stamp={account.stamp} /></span>
      <span>
        <b><bdi>{account.name}</bdi></b>
        {#if inTrouble(account)}<em class="bad">{troubleShort(account)}</em>{:else}<em dir="ltr">{account.address}</em>{/if}
      </span>
      <Icon name={inTrouble(account) ? "alert" : "right"} />
    </button>
  {/each}
  <button class="boxrow" onclick={() => addMailbox()}>
    <span class="pst"><Icon name="plus" /></span><span><b>{t("mailboxes.add")}</b></span>
  </button>
</section>
