<script lang="ts">
  let {
    value = 0,
    indeterminate = false,
    gold = false,
    className = '',
  }: { value?: number; indeterminate?: boolean; gold?: boolean; className?: string } = $props();

  const pct = $derived(Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0)));
</script>

<div
  class="progress {className} {indeterminate ? 'indeterminate' : ''} {gold ? 'gold' : ''}"
  role="progressbar"
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={indeterminate ? undefined : Math.round(pct * 100)}
>
  <div class="progress-fill" style="--value:{pct}"></div>
</div>
