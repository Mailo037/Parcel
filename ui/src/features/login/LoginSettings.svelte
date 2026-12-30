<script lang="ts">
  import { onDestroy } from "svelte";
  import { host } from "$lib/api";
  import { t } from "$lib/i18n";
  import { notices } from "$lib/state/notices.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { changePassword, leave, leaveEverywhere, longEnough } from "./api";
  import { Attempt, fields } from "./entry.svelte";
  import SecretField from "./SecretField.svelte";
  import SendRow from "./SendRow.svelte";

  const attempt = new Attempt();
  let changing = $state(false);
  onDestroy(() => attempt.stop());

  async function submit(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
    event.preventDefault();
    const form = event.currentTarget;
    const read = fields(form);
    if (!longEnough(read("password"))) {
      attempt.problem = t("login.too_short");
      return;
    }
    if (!(await attempt.run(() => changePassword(read("old"), read("password")), t("login.wrong_password")))) return;
    changing = false;
    form.reset();
    notices.say(t("login.changed"));
  }

  /** A new page forgets everything that was on the screen. */
  const out = (end: () => Promise<null>) =>
    void end()
      .then(() => location.reload())
      .catch((error: unknown) => notices.fail(error));

  const askEverywhere = () =>
    notices.ask({
      title: t("login.leave_everywhere_title"),
      text: t("login.leave_everywhere_text"),
      yes: t("login.leave_everywhere"),
      act: () => out(leaveEverywhere),
    });
</script>

{#if host().platform === "web"}
  <div class="login-change">
    <div class="setrow">
      <div><b>{t("login.password")}</b></div>
      <Button aria-expanded={changing} onclick={() => (changing = !changing)}>{t("login.change")}</Button>
    </div>
    <div class="unf" data-open={changing} inert={!changing}>
      <div>
        <form onsubmit={submit} novalidate>
          <p>{t("login.change_text")}</p>
          <input type="text" name="username" autocomplete="username" value="Parcel" readonly hidden />
          <SecretField label={t("login.old_password")} name="old" autocomplete="current-password" />
          <SecretField label={t("login.new_password")} hint={t("login.password_rule")} name="password" autocomplete="new-password" />
          <SendRow {attempt} name={t("login.save")} />
        </form>
      </div>
    </div>
  </div>
  <div class="setrow">
    <div><b>{t("login.this_device")}</b></div>
    <Button onclick={() => out(leave)}>{t("login.leave")}</Button>
  </div>
  <div class="setrow">
    <div><b>{t("login.all_devices")}</b></div>
    <Button onclick={askEverywhere}>{t("login.leave_everywhere")}</Button>
  </div>
{/if}
