<script lang="ts">
  import { t } from "$lib/i18n";
  import { screen } from "$lib/state/screen.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Field from "$lib/ui/Field.svelte";
  import { grow } from "$lib/ui/grow";
  import Icon from "$lib/ui/Icon.svelte";
  import { fadeEdges } from "$lib/ui/scroll";
  import Sheet from "$lib/ui/Sheet.svelte";
  import { confirmRemove, signIn } from ".";
  import { failText } from "./connect.svelte";
  import MailboxCard from "./MailboxCard.svelte";
  import { edit } from "./editing.svelte";
  import StampPicker from "./StampPicker.svelte";

  const { account } = $derived(edit);
  const trouble = $derived(
    !account
      ? ""
      : edit.state.kind === "sign_in_needed"
        ? t("mailboxes.trouble_sign_in", { name: account.name })
        : edit.state.kind === "failed"
          ? failText(edit.state)
          : "",
  );
</script>

<Sheet open={edit.open} label={t("mailboxes.edit")} look="conn" onclose={() => edit.close()}>
  <form
    novalidate
    onsubmit={(event) => {
      event.preventDefault();
      void edit.save();
    }}
  >
    <header><h2 tabindex="-1" data-autofocus>{t("mailboxes.edit")}</h2></header>
    <div class="scroll grow" {@attach fadeEdges} {@attach grow}>
      <div>
        {#if account}
          <div class="step">
            <MailboxCard name={edit.name || account.name} address={account.address} stamp={edit.stamp} />
            {#if trouble}
              <div class="says">
                <Icon name="alert" /><span>{trouble}</span>
                {#if edit.state.kind === "failed"}<Button onclick={() => edit.tryAgain()}>{t("common.try_again")}</Button>{/if}
              </div>
            {/if}
            <div class="flds">
              <Field label={t("mailboxes.name")} bind:value={edit.name} dir="auto" autocomplete="off" maxlength={60} />
              <Field
                label={t("mailboxes.sender_name")}
                bind:value={edit.senderName}
                hint={t("mailboxes.sender_name_text")}
                dir="auto"
                autocomplete="name"
                maxlength={120}
              />
            </div>
            <StampPicker bind:value={edit.stamp} />
            {#if edit.wrong}<p class="wrong" role="alert">{edit.wrong}</p>{/if}
            <div class="rowacts">
              <Button
                icon="refresh"
                kind={edit.state.kind === "sign_in_needed" ? "main" : "plain"}
                onclick={() => {
                  edit.close();
                  signIn(account);
                }}
              >
                {t("mailboxes.sign_in_again")}
              </Button>
              <Button icon="bin" kind="warn" onclick={() => confirmRemove(account)}>{t("mailboxes.remove")}</Button>
            </div>
          </div>
        {/if}
      </div>
    </div>
    <footer class="acts">
      <span class="gap"></span>
      <Button onclick={() => edit.close()}>{t("common.cancel")}</Button>
      <Button kind={edit.state.kind === "sign_in_needed" && !screen.phone ? "plain" : "main"} type="submit" waiting={edit.busy}>
        {t("common.save")}
      </Button>
    </footer>
  </form>
</Sheet>
