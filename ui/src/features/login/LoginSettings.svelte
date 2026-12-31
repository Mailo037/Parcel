<script lang="ts">
  import { onDestroy } from "svelte";
  import { t } from "$lib/i18n";
  import { notices } from "$lib/state/notices.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Field from "$lib/ui/Field.svelte";
  import SettingRow from "$lib/ui/SettingRow.svelte";
  import SettingsPart from "$lib/ui/SettingsPart.svelte";
  import { changePassword, leave, leaveEverywhere, longEnough } from "./api";
  import { Attempt, fields } from "./entry.svelte";
  import SendRow from "./SendRow.svelte";

  const attempt = new Attempt();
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

<SettingsPart name={t("login.devices")}>
  <SettingRow label={t("login.this_device")}>
    <Button onclick={() => out(leave)}>{t("login.leave")}</Button>
  </SettingRow>
  <SettingRow label={t("login.all_devices")}>
    <Button onclick={askEverywhere}>{t("login.leave_everywhere")}</Button>
  </SettingRow>
</SettingsPart>
<SettingsPart name={t("login.change")}>
  <form class="login-change" onsubmit={submit} novalidate>
    <input type="text" name="username" autocomplete="username" value="Parcel" readonly hidden />
    <div class="flds">
      <Field secret label={t("login.old_password")} name="old" autocomplete="current-password" />
      <Field secret label={t("login.new_password")} hint={t("login.password_rule")} name="password" autocomplete="new-password" />
    </div>
    <p>{t("login.change_text")}</p>
    <SendRow {attempt} name={t("login.save")} />
  </form>
</SettingsPart>
