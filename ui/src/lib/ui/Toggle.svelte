<script lang="ts">
  let { on, label, onchange }: { on: boolean; label: string; onchange: (on: boolean) => void } = $props();
</script>

<button type="button" class="tog" role="switch" aria-checked={on} data-on={on} onclick={() => onchange(!on)}>
  <i class="sw"></i><span>{label}</span>
</button>
