<script lang="ts">
  import Icon from "./Icon.svelte";
  import { PAPER } from "./stamps";
</script>

<!-- The stamp that stands for all mailboxes on the phone. -->
<span class="pst allst">
  <svg class="stamp" viewBox="0 0 40 48" aria-hidden="true"><path class="sb" d={PAPER} /></svg>
  <Icon name="all" />
</span>
