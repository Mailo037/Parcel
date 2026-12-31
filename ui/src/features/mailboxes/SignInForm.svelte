<script lang="ts">
  import { host } from "$lib/api";
  import { t, type Key } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import Field from "$lib/ui/Field.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Link from "$lib/ui/Link.svelte";
  import { connect } from "./connect.svelte";
  import MailboxCard from "./MailboxCard.svelte";
  import ServerFields from "./ServerFields.svelte";
  import Steps from "./Steps.svelte";

  const { provider, kind } = $derived(connect);
  const name = $derived(connect.providerName);
  const server = host().platform === "web";
  const page = $derived(provider.app_password_url ?? provider.help_url);
  /** On the phone the keyboard would cover the steps, so nothing is focused there. */
  const first = (empty: boolean) => (empty && !screen.phone) || undefined;
</script>

{#if connect.note}<p class="says">{connect.note}</p>{/if}
{#if connect.again}
  <MailboxCard
    name={connect.again.name}
    address={connect.again.address}
    provider={connect.again.provider}
    stamp={connect.again.stamp}
    color={connect.again.color}
  />
{/if}

{#if kind === "app_password"}
  <p>{t("mailboxes.app_password_text", { provider: name })}</p>
{:else if kind === "oauth"}
  <p>{t("mailboxes.oauth_text", { provider: name })}</p>
{:else if kind === "bridge"}
  <p>{t("mailboxes.bridge_text")}</p>
{:else if provider.imap_off_by_default && !connect.again}
  <p class="says">{t("mailboxes.imap_off", { provider: name })} {@render help()}</p>
{:else if connect.ownServers}
  <p>{t("mailboxes.password_text")}</p>
{/if}

{#if !connect.again && kind !== "bridge"}
  <div class="flds">
    <Field
      label={t("mailboxes.address")}
      bind:value={connect.address}
      wrong={connect.wrong.address}
      placeholder={t("mailboxes.address_example")}
      inputmode="email"
      autocomplete="email"
      technical
      data-autofocus={first(!connect.address)}
      oninput={() => connect.typed("address")}
    />
  </div>
{/if}

{#if kind === "app_password"}
  <Steps
    steps={[
      page && provider.app_password_url
        ? { text: t("mailboxes.app_password_open"), more: openPage }
        : { text: t("mailboxes.app_password_find", { provider: name }), more: page ? help : undefined },
      { text: t("mailboxes.app_password_create") },
      { text: t("mailboxes.app_password_copy") },
    ]}
  />
{:else if kind === "bridge"}
  <Steps
    steps={[
      { text: server ? t("mailboxes.bridge_start_server") : t("mailboxes.bridge_start"), more: provider.help_url ? help : undefined },
      { text: t("mailboxes.bridge_details") },
      { text: t("mailboxes.bridge_copy") },
    ]}
  />
{/if}

{#if kind !== "oauth"}
  <div class="flds">
    {#if kind === "bridge" && !connect.again}
      <Field
        label={t("mailboxes.user_name")}
        bind:value={connect.userName}
        wrong={connect.wrong.user}
        inputmode="email"
        autocomplete="off"
        technical
        data-autofocus={first(!connect.userName)}
        oninput={() => connect.typed("user")}
      />
      {#if connect.asksAddress}
        <Field
          label={t("mailboxes.address")}
          bind:value={connect.address}
          wrong={connect.wrong.address}
          placeholder={t("mailboxes.address_example")}
          inputmode="email"
          autocomplete="email"
          technical
          oninput={() => connect.typed("address")}
        />
      {/if}
    {/if}
    <Field
      label={kind === "app_password" ? t("mailboxes.app_password") : t("mailboxes.password")}
      bind:value={connect.password}
      wrong={connect.wrong.password}
      secret
      autocomplete={kind === "password" ? "current-password" : "off"}
      data-autofocus={first(kind === "password" || connect.again !== null)}
      oninput={() => connect.typed("password")}
    />
  </div>
{/if}
{#if kind === "app_password" && provider.app_password_url}
  <p class="small">
    {t("mailboxes.app_password_two_step", { provider: name })}
    {#if provider.help_url}{@render help()}{/if}
  </p>
{/if}

{#if connect.wrong.form}<p class="wrong" role="alert">{connect.wrong.form}</p>{/if}
{#if connect.ownServers}<ServerFields />{/if}
{#each connect.kinds.filter((other) => other !== kind) as other (other)}
  <button type="button" class="lnk" onclick={() => connect.use(other)}>{t(`mailboxes.use_${other}` as Key, { provider: name })}</button>
{/each}

{#snippet openPage()}
  <Link href={provider.app_password_url!} class="btn"><Icon name="open" />{t("mailboxes.app_password_page")}</Link>
{/snippet}
{#snippet help()}
  {#if provider.help_url}<Link href={provider.help_url} class="out">{t("mailboxes.help", { provider: name })}</Link>{/if}
{/snippet}
