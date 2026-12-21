<script lang="ts">
  let {
    checked = $bindable(false),
    disabled = false,
    label,
    id,
    onChange,
  }: {
    checked?: boolean;
    disabled?: boolean;
    label?: string;
    id?: string;
    onChange?: (value: boolean) => void;
  } = $props();

  function toggle() {
    if (disabled) return;
    checked = !checked;
    onChange?.(checked);
  }
</script>

<button
  {id}
  type="button"
  role="switch"
  aria-checked={checked}
  aria-label={label}
  class="switch"
  class:on={checked}
  disabled={disabled}
  onclick={toggle}
>
  <span class="switch-knob"></span>
</button>

<style>
  .switch {
    position: relative;
    width: 42px;
    height: 24px;
    flex: none;
    border-radius: 999px;
    background: var(--surface-3);
    border: 1px solid var(--border);
    transition:
      background-color var(--dur-base) var(--ease-out),
      border-color var(--dur-base) var(--ease-out);
  }
  .switch.on {
    background: var(--grad-accent);
    border-color: transparent;
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  .switch:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
  .switch-knob {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.35);
    transition: transform var(--dur-base) var(--ease-spring);
  }
  .switch.on .switch-knob {
    transform: translate3d(18px, 0, 0);
  }
</style>
