<script lang="ts">
  let {
    value = 0,
    size = 22,
    stroke = 2.5,
    className = '',
  }: { value?: number; size?: number; stroke?: number; className?: string } = $props();

  const radius = $derived((size - stroke) / 2);
  const circumference = $derived(2 * Math.PI * radius);
  const pct = $derived(Math.max(0, Math.min(1, value)));
  const offset = $derived(circumference * (1 - pct));
</script>

<svg class="ring {className}" width={size} height={size} viewBox="0 0 {size} {size}" aria-hidden="true">
  <circle
    cx={size / 2}
    cy={size / 2}
    r={radius}
    fill="none"
    stroke="currentColor"
    stroke-opacity="0.22"
    stroke-width={stroke}
  />
  <circle
    class="ring-value"
    cx={size / 2}
    cy={size / 2}
    r={radius}
    fill="none"
    stroke="currentColor"
    stroke-width={stroke}
    stroke-linecap="round"
    stroke-dasharray={circumference}
    stroke-dashoffset={offset}
    transform="rotate(-90 {size / 2} {size / 2})"
  />
</svg>

<style>
  .ring {
    display: block;
    flex: none;
  }
  .ring-value {
    transition: stroke-dashoffset var(--dur-base) linear;
  }
</style>
