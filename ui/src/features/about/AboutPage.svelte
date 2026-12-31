<script lang="ts">
  import { host, type Updates } from "$lib/api";
  import { dayDistance, fileSize, shortDate, t, time } from "$lib/i18n";
  import { errorText } from "$lib/state/notices.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Link from "$lib/ui/Link.svelte";
  import SettingRow from "$lib/ui/SettingRow.svelte";
  import SettingsPart from "$lib/ui/SettingsPart.svelte";
  import Toggle from "$lib/ui/Toggle.svelte";
  import { updates } from "./updates.svelte";
  import { SOURCE, notes } from "./words";

  /** The versions that were skipped on the way to the newest are folded away until somebody asks for them. */
  let missed = $state(false);

  /** Errors that tell the person something. Any other is a plain "that did not work". */
  const TOLD = new Set(["offline", "timeout", "rate_limited", "download_damaged", "storage"]);
  const when = (at: number) => (dayDistance(at) === 0 ? time(at) : shortDate(at));

  /** The line about the newest version when nothing is on its way. */
  function status(now: Updates): { label: string; text?: string } {
    const failed = now.phase.kind === "failed" ? now.phase.error : null;
    const label = now.newer
      ? t("about.available", { version: now.newer.version })
      : now.checked_at
        ? t("about.up_to_date")
        : t("about.never_checked");
    let text: string | undefined;
    if (now.blocked_until) text = t("about.waiting", { time: when(now.blocked_until) });
    else if (failed) text = TOLD.has(failed.code) ? errorText(failed) : t("about.failed");
    else if (now.checked_at) text = t("about.checked", { when: when(now.checked_at) });
    return { label, text };
  }
</script>

<div class="about">
  <img src="./icon.svg" alt="" width="64" height="64" />
  <div>
    <h3>Parcel</h3>
    <p>{t("about.tagline")}</p>
    {#if updates.now}<p>{t("about.version", { version: updates.now.version })}</p>{/if}
  </div>
</div>

{#if updates.now}
  {const now = $derived(updates.now)}
  <SettingsPart name={t("about.updates")}>
    {#if !now.supported}
      <p class="aboutnote">{host().platform === "web" ? t("about.web") : t("about.manual")}</p>
    {:else if now.phase.kind === "downloading" && now.newer}
      {const { done, total } = $derived(now.phase)}
      <SettingRow
        label={t("about.downloading", { version: now.newer.version })}
        text={t("about.progress", { done: fileSize(done), total: fileSize(total) })}
      >
        <span class="bar" role="progressbar" aria-label={t("about.updates")} aria-valuemin={0} aria-valuemax={total} aria-valuenow={done}>
          <i style:inline-size="{total ? (100 * done) / total : 0}%"></i>
        </span>
      </SettingRow>
    {:else if now.phase.kind === "ready" && now.newer}
      <SettingRow label={t("about.ready", { version: now.newer.version })} text={t("about.ready_text")}>
        <Button kind="main" waiting={updates.installing} onclick={() => updates.install()}>{updates.installName}</Button>
      </SettingRow>
    {:else}
      {const { label, text } = $derived(status(now))}
      <SettingRow {label} {text}>
        {#if now.newer && now.newer.size > 0}
          <Button kind="main" icon="download" onclick={() => updates.download()}>
            {t("about.download", { size: fileSize(now.newer.size) })}
          </Button>
        {:else}
          <Button
            icon="refresh"
            waiting={now.phase.kind === "checking"}
            disabled={now.blocked_until !== undefined}
            onclick={() => updates.check()}
          >
            {t("about.check")}
          </Button>
        {/if}
      </SettingRow>
    {/if}
    {#if now.supported}
      <Toggle on={now.auto} label={t("about.auto")} onchange={(on) => updates.setAuto(on)} />
    {/if}
  </SettingsPart>

  {#if now.newer && (now.newer.notes || now.newer.earlier.length > 0)}
    <SettingsPart name={t("about.whats_new", { version: now.newer.version })}>
      {#if now.newer.notes}<p class="aboutnote">{notes(now.newer.notes)}</p>{/if}
      {#if now.newer.earlier.length > 0}
        <button type="button" class="missed" aria-expanded={missed} onclick={() => (missed = !missed)}>
          <span>
            <b>{t("about.missed")}</b>
            <small>{now.newer.earlier.map((release) => release.version).join(", ")}</small>
          </span>
          <Icon name="down" />
        </button>
        <div class="unf" data-open={missed} inert={!missed}>
          <div class="missedlist">
            {#each now.newer.earlier as release (release.version)}
              <h4>{t("about.whats_new", { version: release.version })}</h4>
              <p class="aboutnote">{notes(release.notes)}</p>
            {/each}
          </div>
        </div>
      {/if}
    </SettingsPart>
  {/if}
{/if}

<SettingsPart name={t("about.more")}>
  <SettingRow label={t("about.source")} text={t("about.source_text")}>
    <Link href={SOURCE}>{t("about.open_source")}</Link>
  </SettingRow>
</SettingsPart>
