<script lang="ts">
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";
  import Field from "$lib/ui/Field.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { confirmRemove, signIn } from ".";
  import { failText } from "./connect.svelte";
  import { edit } from "./editing.svelte";
  import MailboxCard from "./MailboxCard.svelte";
  import ColorPicker from "./ColorPicker.svelte";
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

{#if account}
  <form
    class="editbox"
    novalidate
    onsubmit={(event) => {
      event.preventDefault();
      void edit.save();
    }}
  >
    <MailboxCard
      name={edit.name || account.name}
      address={account.address}
      provider={account.provider}
      stamp={edit.stamp}
      color={edit.color}
    />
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
    <StampPicker bind:value={edit.stamp} of={{ name: edit.name || account.name, provider: account.provider, color: edit.color }} />
    <ColorPicker bind:value={edit.color} />
    {#if edit.wrong}<p class="wrong" role="alert">{edit.wrong}</p>{/if}
    <footer class="acts">
      <Button icon="bin" kind="warn" onclick={() => confirmRemove(account)}>{t("mailboxes.remove")}</Button>
      <Button icon="refresh" onclick={() => signIn(account)}>{t("mailboxes.sign_in_again")}</Button>
      <span class="gap"></span>
      <Button kind="main" type="submit" waiting={edit.busy}>{t("common.save")}</Button>
    </footer>
  </form>
{/if}
