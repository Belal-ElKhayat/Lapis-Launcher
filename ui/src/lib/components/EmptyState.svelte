<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { IconComp } from '../ui-types';

  let {
    icon: Icon,
    title,
    text = '',
    children,
    compact = false,
  }: {
    icon?: IconComp;
    title: string;
    text?: string;
    children?: Snippet;
    compact?: boolean;
  } = $props();
</script>

<div class="empty" class:compact>
  {#if Icon}
    <div class="empty-icon" aria-hidden="true"><Icon size={compact ? 22 : 28} /></div>
  {/if}
  <div class="empty-copy">
    <h3>{title}</h3>
    {#if text}<p class="muted">{text}</p>{/if}
  </div>
  {#if children}
    <div class="empty-actions">{@render children()}</div>
  {/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 14px;
    padding: 56px 28px;
    border: 1px dashed var(--border-strong);
    border-radius: var(--radius-lg);
    background:
      radial-gradient(420px 200px at 50% 0%, var(--accent-softer), transparent 70%),
      var(--surface-inset);
  }
  .empty.compact {
    padding: 30px 20px;
    gap: 10px;
  }
  .empty-icon {
    display: grid;
    place-items: center;
    width: 60px;
    height: 60px;
    border-radius: 18px;
    background: var(--accent-soft);
    color: var(--accent-2);
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .compact .empty-icon {
    width: 46px;
    height: 46px;
    border-radius: 14px;
  }
  .empty-copy {
    max-width: 440px;
  }
  .empty-copy p {
    margin-top: 6px;
    font-size: 13.5px;
  }
  .empty-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-top: 4px;
  }
</style>
