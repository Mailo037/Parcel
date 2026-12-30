<script lang="ts">
  import type { Security } from "$lib/api";
  import { t, type Key } from "$lib/i18n";
  import Field from "$lib/ui/Field.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Segments from "$lib/ui/Segments.svelte";
  import { domainOf, isThisComputer, withSecurity, type ServerForm } from "./connect";
  import { connect } from "./connect.svelte";

  const parts = [
    { id: "imap", title: "mailboxes.incoming" },
    { id: "smtp", title: "mailboxes.outgoing" },
  ] as const satisfies { id: keyof ServerForm; title: Key }[];
  const domain = $derived(domainOf(connect.address) || "example.com");

  const choices = (host: string, now: Security): Security[] =>
    isThisComputer(host) || now === "none" ? ["tls", "starttls", "none"] : ["tls", "starttls"];
</script>

<div class="servers">
  <button
    type="button"
    class="more"
    aria-expanded={connect.serversOpen}
    aria-controls="connect-servers"
    onclick={() => (connect.serversOpen = !connect.serversOpen)}
  >
    <span>{t("mailboxes.servers")}</span><Icon name="down" />
  </button>
  {#if connect.wrong.servers}<p class="wrong" role="alert">{connect.wrong.servers}</p>{/if}
  <div class="unf" id="connect-servers" data-open={connect.serversOpen} inert={!connect.serversOpen}>
    <div>
      {#each parts as { id, title } (id)}
        {const entry = $derived(connect.servers[id])}
        <fieldset class="flds">
          <legend>{t(title)}</legend>
          <Field
            label={t("mailboxes.host")}
            bind:value={connect.servers[id].host}
            wrong={connect.wrong[`${id}_host`]}
            placeholder="{id}.{domain}"
            inputmode="url"
            autocomplete="off"
            technical
            oninput={() => {
              connect.serversTouched();
              connect.typed(`${id}_host`);
            }}
          />
          <Field
            label={t("mailboxes.port")}
            bind:value={connect.servers[id].port}
            wrong={connect.wrong[`${id}_port`]}
            inputmode="numeric"
            autocomplete="off"
            maxlength={5}
            technical
            oninput={() => {
              connect.serversTouched();
              connect.typed(`${id}_port`);
            }}
          />
          <Segments
            label={t("mailboxes.security")}
            value={entry.security}
            options={choices(entry.host, entry.security).map((security) => ({
              id: security,
              name: t(`mailboxes.security_${security}` as Key),
            }))}
            onchange={(security) => {
              connect.servers[id] = withSecurity(id, entry, security);
              connect.serversTouched();
            }}
          />
        </fieldset>
      {/each}
      {#if connect.kind !== "bridge"}
        <div class="flds">
          <Field
            label={t("mailboxes.user_name")}
            bind:value={connect.userName}
            placeholder={connect.address || t("mailboxes.address_example")}
            autocomplete="off"
            technical
            oninput={() => connect.serversTouched()}
          />
        </div>
      {/if}
    </div>
  </div>
</div>
