<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import { t } from "$lib/i18n";
  import IconButton from "./IconButton.svelte";

  interface Props extends Omit<HTMLInputAttributes, "value" | "type"> {
    label: string;
    /** Left out, the browser keeps it, and the form is read when it is sent. */
    value?: string;
    /** What is wrong with it. Stands right below. */
    wrong?: string;
    /** A quiet explanation below. */
    hint?: string;
    /** Passwords: dots, and a button that shows the letters. */
    secret?: boolean;
    /** Addresses, servers and passwords read from left to right in every language and are never corrected. */
    technical?: boolean;
  }
  let { label, value = $bindable(), wrong, hint, secret = false, technical = secret, oninput, ...rest }: Props = $props();
  const id = $props.id();
  let shown = $state(false);

  // Nobody should find a password readable that they typed an hour ago.
  $effect(() => {
    if (value === "") shown = false;
  });
</script>

<div class="field">
  <div class="fld" data-wrong={Boolean(wrong)}>
    <label for={id}>{label}</label>
    <input
      {id}
      type={secret && !shown ? "password" : "text"}
      {value}
      oninput={(event) => {
        value = event.currentTarget.value;
        oninput?.(event);
      }}
      aria-invalid={Boolean(wrong)}
      aria-describedby={wrong || hint ? `${id}-text` : undefined}
      {...technical ? { dir: "ltr", autocapitalize: "none", autocorrect: "off", spellcheck: false } : {}}
      {...rest}
    />
    {#if secret}
      <IconButton
        size="sm"
        icon={shown ? "hide" : "show"}
        label={shown ? t("common.password_hide") : t("common.password_show")}
        onclick={() => (shown = !shown)}
      />
    {/if}
  </div>
  {#if wrong}<p class="wrong" id="{id}-text" role="alert">{wrong}</p>{:else if hint}<p id="{id}-text">{hint}</p>{/if}
</div>
