<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import { t } from "$lib/i18n";
  import Icon from "./Icon.svelte";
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
    /** `search`: a magnifier stands in place of the label, which is only read out, and a button empties the field. */
    look?: "search";
    /** `head`: it stands on the blue head of the phone and takes its colours. */
    on?: "head";
    /** What the button of a search field does. */
    onclear?: () => void;
    input?: HTMLInputElement;
  }
  let {
    label,
    value = $bindable(),
    wrong,
    hint,
    secret = false,
    technical = secret,
    look,
    on,
    onclear,
    input = $bindable(),
    oninput,
    ...rest
  }: Props = $props();
  const id = $props.id();
  let shown = $state(false);
  const finds = $derived(look === "search");

  // Nobody should find a password readable that they typed an hour ago.
  $effect(() => {
    if (value === "") shown = false;
  });
</script>

<div class="field" data-look={look} data-on={on}>
  <div class="fld" data-wrong={Boolean(wrong)}>
    {#if finds}<Icon name="search" />{:else}<label for={id}>{label}</label>{/if}
    <input
      {id}
      bind:this={input}
      type={secret && !shown ? "password" : "text"}
      {value}
      oninput={(event) => {
        value = event.currentTarget.value;
        oninput?.(event);
      }}
      aria-label={finds ? label : undefined}
      aria-invalid={Boolean(wrong)}
      aria-describedby={wrong || hint ? `${id}-text` : undefined}
      {...finds ? { enterkeyhint: "search", autocomplete: "off", spellcheck: false, dir: "auto" } : {}}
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
    {#if finds}
      <IconButton size="sm" icon="x" label={t("common.clear")} data-show={Boolean(value)} onclick={onclear} />
    {/if}
  </div>
  {#if wrong}<p class="wrong" id="{id}-text" role="alert">{wrong}</p>{:else if hint}<p id="{id}-text">{hint}</p>{/if}
</div>
