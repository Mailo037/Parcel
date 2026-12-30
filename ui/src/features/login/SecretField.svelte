<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import { t } from "$lib/i18n";

  interface Props extends HTMLInputAttributes {
    label: string;
    /** Below the field. */
    hint?: string;
    /** Hidden while typing, with a button that shows it. */
    secret?: boolean;
  }
  let { label, hint, secret = true, ...rest }: Props = $props();
  const id = $props.id();
  let shown = $state(false);
</script>

<div class="login-secret">
  <label for={id}>{label}</label>
  <div>
    <input
      {id}
      type={secret && !shown ? "password" : "text"}
      dir="ltr"
      autocapitalize="none"
      autocorrect="off"
      spellcheck="false"
      aria-describedby={hint ? `${id}-hint` : undefined}
      {...rest}
    />
    {#if secret}
      <button
        type="button"
        class="lnk"
        aria-label={shown ? t("login.hide_password") : t("login.show_password")}
        onclick={() => (shown = !shown)}
      >
        {shown ? t("login.hide") : t("login.show")}
      </button>
    {/if}
  </div>
  {#if hint}<small id="{id}-hint">{hint}</small>{/if}
</div>
