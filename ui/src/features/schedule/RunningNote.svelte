<script lang="ts">
  import { host } from "$lib/api";
  import { t } from "$lib/i18n";
  import Button from "$lib/ui/Button.svelte";

  /** A computer does not wake Parcel at the right time, and iOS only when it likes. Android does, and the server never sleeps. */
  const asleep = !["web", "android"].includes(host().platform);

  /** Android keeps to the minute only when the person allows it. */
  let late = $state(false);
  async function look() {
    const allowed = await host()
      .phone?.allowed()
      .catch(() => undefined);
    late = allowed?.onTime === false;
  }
  void look();

  function allow() {
    host().phone?.openSettings("on_time");
    void look();
  }
</script>

<!-- The person may have been on the page of Android and changed it there. -->
<svelte:document onvisibilitychange={() => !document.hidden && void look()} />

{#if asleep}<p class="running">{t("when.running")}</p>{/if}
{#if late}
  <div class="running">
    <p>{t("phone.on_time_off")}</p>
    <Button onclick={allow}>{t("phone.allow_on_time")}</Button>
  </div>
{/if}
