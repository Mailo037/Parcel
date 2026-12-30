<script lang="ts">
  import Button from "$lib/ui/Button.svelte";
  import { waitText, type Attempt } from "./entry.svelte";

  /** The end of a form with a password: what went wrong, and the button, which also counts the wait down. */
  let { attempt, name }: { attempt: Attempt; name: string } = $props();
</script>

<div class="login-send">
  <div class="unf" data-open={attempt.problem !== ""}>
    <div><p class="login-wrong" role="alert">{attempt.problem}</p></div>
  </div>
  <Button kind={attempt.wait > 0 ? "plain" : "main"} type="submit" waiting={attempt.busy} disabled={attempt.wait > 0}>
    {attempt.wait > 0 ? waitText(attempt.wait) : name}
  </Button>
</div>
