<script lang="ts">
  import type { TabItem } from '../ui-types';

  let {
    tabs,
    active,
    onChange,
  }: { tabs: TabItem[]; active: string; onChange: (id: string) => void } = $props();

  function onKeydown(e: KeyboardEvent, index: number) {
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft') return;
    e.preventDefault();
    const dir = e.key === 'ArrowRight' ? 1 : -1;
    const next = tabs[(index + dir + tabs.length) % tabs.length];
    onChange(next.id);
    const el = document.getElementById(`tab-${next.id}`);
    el?.focus();
  }
</script>

<div class="tabs no-scrollbar" role="tablist">
  {#each tabs as tab, i (tab.id)}
    {@const Icon = tab.icon}
    <button
      id="tab-{tab.id}"
      type="button"
      role="tab"
      aria-selected={active === tab.id}
      tabindex={active === tab.id ? 0 : -1}
      class="tab"
      class:active={active === tab.id}
      onclick={() => onChange(tab.id)}
      onkeydown={(e) => onKeydown(e, i)}
    >
      {#if Icon}<Icon size={15} />{/if}
      <span>{tab.label}</span>
      {#if tab.count != null}<span class="tab-count">{tab.count}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs {
    display: flex;
    align-items: center;
    gap: 4px;
    border-bottom: 1px solid var(--border);
    overflow-x: auto;
    overflow-y: hidden;
  }
  .tab {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 44px;
    padding: 0 14px;
    color: var(--text-muted);
    font-weight: 600;
    font-size: 13.5px;
    white-space: nowrap;
    transition: color var(--dur-fast) var(--ease-out);
  }
  .tab:hover {
    color: var(--text);
  }
  .tab::after {
    content: '';
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: -1px;
    height: 2px;
    border-radius: 2px;
    background: var(--grad-accent);
    transform: scaleX(0);
    transform-origin: center;
    transition: transform var(--dur-base) var(--ease-spring);
  }
  .tab.active {
    color: var(--text);
  }
  .tab.active::after {
    transform: scaleX(1);
  }
  .tab-count {
    display: inline-grid;
    place-items: center;
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-2);
    font-size: 11px;
    font-weight: 700;
  }
  .tab.active .tab-count {
    background: var(--accent-soft);
    color: var(--accent-2);
  }
</style>
