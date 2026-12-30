<script lang="ts">
  import type { Mail } from "$lib/api";
  import PlainText from "./PlainText.svelte";

  let { mail }: { mail: Mail } = $props();
</script>

<!-- HTML mail gets its own frame, see HtmlFrame.svelte. -->
<PlainText text={mail.body.text} />
