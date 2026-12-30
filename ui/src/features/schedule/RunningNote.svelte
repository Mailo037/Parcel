<script lang="ts">
  import { host } from "$lib/api";
  import { t } from "$lib/i18n";

  /** A computer does not wake Parcel at the right time. Android does, and the server never sleeps. */
  const asleep = !["web", "android"].includes(host().platform);
</script>

{#if asleep}<p class="running">{t("when.running")}</p>{/if}
