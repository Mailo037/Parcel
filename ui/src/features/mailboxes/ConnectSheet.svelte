<script lang="ts">
  import { tick, untrack } from "svelte";
  import { host } from "$lib/api";
  import { t, type Key } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { arrives, leaves } from "$lib/ui/elastic";
  import Field from "$lib/ui/Field.svelte";
  import { grow } from "$lib/ui/grow";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Link from "$lib/ui/Link.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { inGroups, isThisComputer, OTHER } from "./connect";
  import { connect, type Step } from "./connect.svelte";
  import MailboxCard from "./MailboxCard.svelte";
  import ProviderMark from "./ProviderMark.svelte";
  import SignInForm from "./SignInForm.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import StampPicker from "./StampPicker.svelte";

  const WHY: Record<string, Key> = {
    proton: "mailboxes.stuck_proton",
    outlook: "mailboxes.stuck_outlook",
    tuta: "mailboxes.stuck_tuta",
  };

  const { step, provider, kind } = $derived(connect);
  const tiles = $derived([...connect.providers.filter((entry) => entry.featured && entry.id !== OTHER.id), OTHER]);
  const title = $derived.by(() => {
    if (step === "start") return t("mailboxes.add");
    if (step === "certificate") return t("mailboxes.certificate_title");
    if (step === "stuck") return t("mailboxes.stuck_title", { provider: connect.providerName });
    if (step === "done") return t("mailboxes.done_title", { name: connect.done?.name ?? "" });
    if (connect.again) return t("mailboxes.sign_in_title", { name: connect.again.name });
    return provider.id === OTHER.id ? t("mailboxes.other") : t("mailboxes.connect_to", { provider: provider.name });
  });
  const back = $derived((step === "sign_in" || step === "stuck") && !connect.again);
  /** Bridge on the same computer is the usual case. For every other server the careful answer comes first. */
  const usual = $derived(kind === "bridge" && isThisComputer(connect.servers.imap.host));
  /** The steps lie side by side in this order. A new one comes from where it lies. */
  const ORDER: Step[] = ["start", "stuck", "sign_in", "waiting", "certificate", "done"];
  let last: Step = "start";
  let x = 0;
  function way() {
    if (step !== last) x = ORDER.indexOf(step) < ORDER.indexOf(last) ? -1 : 1;
    last = step;
    return { x };
  }
  let form: HTMLFormElement;

  // Every new step takes the keyboard along, and after an error the first wrong field gets it.
  // Nothing moves while somebody types, although that clears errors.
  $effect(() => {
    void step;
    void kind;
    void connect.failed;
    const wrong = untrack(() => Object.keys(connect.wrong).length > 0);
    if (!connect.open) return;
    void tick().then(() => {
      // The step before this one may still be on its way out.
      const target = form.querySelector<HTMLElement>(`${wrong ? "[aria-invalid=true]" : "[data-autofocus]"}:not([inert] *)`);
      if (target) target.focus({ preventScroll: !wrong });
      else if (!wrong && !form.contains(document.activeElement)) form.querySelector<HTMLElement>("h2")?.focus({ preventScroll: true });
    });
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (step === "start") void connect.next();
    else if (step === "done") void connect.finish();
    else if (step === "sign_in") void (kind === "oauth" ? connect.openPage() : connect.send());
  }
</script>

<Sheet open={connect.open} label={title} look="conn" onclose={() => connect.close()}>
  <form bind:this={form} novalidate onsubmit={submit}>
    <header>
      {#if back}<IconButton icon="back" label={t("common.back")} onclick={() => connect.back()} />{/if}
      <h2 tabindex="-1" data-autofocus={screen.phone || step === "done" || undefined}>{title}</h2>
    </header>
    <div class="scroll grow" {@attach fadeEdges} {@attach grow}>
      <div>
        {#key `${step} ${kind}`}
          <div class="step" in:arrives={{ way, far: 48 }} out:leaves={{ way }}>
            {#if step === "start"}
              <p>{t("mailboxes.pick")}</p>
              <div class="provs">
                {#each tiles as tile (tile.id)}
                  <button type="button" class="prov" onclick={() => connect.pick(tile)}>
                    <ProviderMark provider={tile} /><span>{tile.name || t("mailboxes.other")}</span>
                  </button>
                {/each}
              </div>
              <div class="flds">
                <Field
                  label={t("mailboxes.address")}
                  bind:value={connect.address}
                  wrong={connect.wrong.address}
                  placeholder={t("mailboxes.address_example")}
                  inputmode="email"
                  autocomplete="email"
                  enterkeyhint="next"
                  technical
                  data-autofocus={!screen.phone || undefined}
                  oninput={() => connect.typed("address")}
                />
              </div>
              {#if connect.wrong.form}<p class="wrong" role="alert">{connect.wrong.form}</p>{/if}
            {:else if step === "sign_in"}
              <SignInForm />
            {:else if step === "waiting"}
              <p>{t("mailboxes.oauth_waiting_text")}</p>
              {#if connect.wrong.form}<p class="wrong" role="alert">{connect.wrong.form}</p>{/if}
              <button type="button" class="lnk" onclick={() => connect.showPage()}>{t("mailboxes.oauth_open_again")}</button>
            {:else if step === "certificate"}
              <p>
                {kind !== "bridge"
                  ? t("mailboxes.certificate_text")
                  : host().platform === "web"
                    ? t("mailboxes.certificate_bridge_server")
                    : t("mailboxes.certificate_bridge")}
              </p>
              <dl class="print">
                <dt>{t("mailboxes.host")}</dt>
                <dd><bdi dir="ltr">{connect.servers.imap.host}</bdi></dd>
                <dt>{t("mailboxes.certificate_print")}</dt>
                <dd dir="ltr" class="groups">
                  {#each inGroups(connect.fingerprint) as group, index (index)}<span>{group}</span>{/each}
                </dd>
              </dl>
            {:else if step === "stuck"}
              <p>{t(WHY[provider.id] ?? "mailboxes.stuck_other", { provider: connect.providerName })}</p>
              {#if provider.help_url}
                <p><Link href={provider.help_url} class="out">{t("mailboxes.help", { provider: connect.providerName })}</Link></p>
              {/if}
            {:else if connect.done}
              <p>{t("mailboxes.done_text")}</p>
              <MailboxCard
                name={connect.name || connect.done.name}
                address={connect.done.address}
                provider={connect.done.provider}
                stamp={connect.stamp}
                color={connect.color}
              />
              <div class="flds">
                <Field label={t("mailboxes.name")} bind:value={connect.name} dir="auto" autocomplete="off" maxlength={60} />
              </div>
              <StampPicker
                bind:value={connect.stamp}
                of={{ name: connect.name || connect.done.name, provider: connect.done.provider, color: connect.color }}
              />
              <ColorPicker bind:value={connect.color} />
              {#if connect.wrong.form}<p class="wrong" role="alert">{connect.wrong.form}</p>{/if}
            {/if}
          </div>
        {/key}
      </div>
    </div>
    <footer class="acts">
      <span class="gap"></span>
      {#if step === "start"}
        <Button onclick={() => connect.close()}>{t("common.cancel")}</Button>
        <Button kind="main" type="submit" waiting={connect.busy}>{t("common.continue")}</Button>
      {:else if step === "sign_in"}
        <Button onclick={() => connect.close()}>{t("common.cancel")}</Button>
        {#if kind === "oauth"}
          <Button kind="main" type="submit" icon="open" waiting={connect.busy}>
            {t("mailboxes.oauth_button", { provider: connect.providerName })}
          </Button>
        {:else}
          <Button kind="main" type="submit" waiting={connect.busy}>
            {connect.busy ? t("mailboxes.checking") : connect.again ? t("mailboxes.sign_in") : t("mailboxes.connect")}
          </Button>
        {/if}
      {:else if step === "waiting"}
        <Button onclick={() => connect.stopWaiting()}>{t("common.cancel")}</Button>
        <Button kind="main" waiting>{t("mailboxes.oauth_waiting", { provider: connect.providerName })}</Button>
      {:else if step === "certificate"}
        <Button kind={usual ? "plain" : "main"} data-autofocus onclick={() => connect.distrust()}>
          {t("mailboxes.certificate_refuse")}
        </Button>
        <Button kind={usual ? "main" : "plain"} waiting={connect.busy} onclick={() => connect.trust()}>
          {t("mailboxes.certificate_trust")}
        </Button>
      {:else if step === "stuck"}
        <Button kind="main" data-autofocus onclick={() => connect.close()}>{t("common.close")}</Button>
      {:else}
        <Button icon="plus" disabled={connect.busy} onclick={() => connect.finish(true)}>{t("mailboxes.add_another")}</Button>
        <Button kind="main" type="submit" waiting={connect.busy}>{t("common.done")}</Button>
      {/if}
    </footer>
  </form>
</Sheet>
