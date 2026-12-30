<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fade } from "svelte/transition";
  import { t } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import Field from "$lib/ui/Field.svelte";
  import Mark from "$lib/ui/Mark.svelte";
  import Postmark from "$lib/ui/Postmark.svelte";
  import Stamp from "$lib/ui/Stamp.svelte";
  import { enter, loginStatus, longEnough, setUp } from "./api";
  import { Attempt, entry, fields } from "./entry.svelte";
  import SendRow from "./SendRow.svelte";

  let { onpass }: { onpass: () => void } = $props();

  const setup = $derived(entry.status === "setup");
  const title = $derived(setup ? t("login.setup_title") : t("login.title"));
  const attempt = new Attempt();
  let form: HTMLFormElement;

  onMount(() => {
    // On a phone the keyboard would cover half of the page before anybody asked for it.
    if (!screen.phone) focus(setup ? "code" : "password");
    return () => attempt.stop();
  });

  function focus(name: string) {
    const input = form.elements.namedItem(name) as HTMLInputElement;
    input.focus();
    input.select();
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const read = fields(form);
    const [code, password] = [read("code"), read("password")];
    if (setup && !code) return focus("code");
    if (!password) return focus("password");
    if (setup && !longEnough(password)) {
      attempt.problem = t("login.too_short");
      return focus("password");
    }
    const send = () => (setup ? setUp(code, password) : enter(password));
    if (await attempt.run(send, setup ? t("login.wrong_code") : t("login.wrong_password"))) return onpass();
    // Somebody may have set a password meanwhile, or taken it back on the server.
    entry.status = await loginStatus().catch(() => entry.status);
    await tick();
    focus(setup ? "code" : "password");
  }
</script>

{#snippet content()}
  <form bind:this={form} onsubmit={submit} novalidate>
    {#if setup}<p>{t("login.setup_text")}</p>{/if}
    <!-- Password managers want a name to go with the password. -->
    <input type="text" name="username" autocomplete="username" value="Parcel" readonly hidden />
    <div class="flds">
      {#if setup}
        <Field label={t("login.code")} technical name="code" autocomplete="one-time-code" autocapitalize="characters" />
      {/if}
      {#key setup}
        <Field
          secret
          label={setup ? t("login.new_password") : t("login.password")}
          hint={setup ? t("login.password_rule") : undefined}
          name="password"
          autocomplete={setup ? "new-password" : "current-password"}
          aria-invalid={attempt.problem !== ""}
        />
      {/key}
    </div>
    <SendRow {attempt} name={setup ? t("login.set_up") : t("login.enter")} />
  </form>
{/snippet}

<!-- An envelope with the address of this server on it. -->
<main class="entry" out:fade={{ duration: 160 }}>
  {#if screen.phone}
    <header class="phd">
      <div class="ptitle">
        <h1>{title}</h1>
        <span>{location.host}</span>
      </div>
      <span class="pst"><Stamp stamp="private" /></span>
    </header>
    <div class="sheetbox"><div class="scroll">{@render content()}</div></div>
  {:else}
    <div class="brand"><Mark /><span class="word">Parcel</span></div>
    <div class="panel">
      <header class="face paper" data-tone="home">
        <div>
          <h1>{title}</h1>
          <span>{location.host}</span>
        </div>
        <div class="post">
          <Postmark date={Date.now()} />
          <span class="big"><Stamp stamp="private" /></span>
        </div>
      </header>
      {@render content()}
    </div>
  {/if}
</main>
