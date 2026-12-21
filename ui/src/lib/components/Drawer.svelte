<script lang="ts">
  import type { Snippet } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { X } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { t } from '../i18n';

  let {
    open = $bindable(false),
    title = '',
    subtitle = '',
    width = 480,
    onClose,
    children,
    footer,
    headerExtra,
  }: {
    open?: boolean;
    title?: string;
    subtitle?: string;
    width?: number;
    onClose?: () => void;
    children: Snippet;
    footer?: Snippet;
    headerExtra?: Snippet;
  } = $props();

  function close() {
    if (onClose) onClose();
    else open = false;
  }

  function onKeydown(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      e.stopPropagation();
      close();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
  <div class="drawer-layer">
    <button
      class="drawer-backdrop"
      type="button"
      tabindex="-1"
      aria-label={t.common.close}
      onclick={close}
      transition:fade={{ duration: app.dur(200) }}
    ></button>
    <div
      class="drawer-panel glass"
      role="dialog"
      aria-modal="true"
      aria-label={title || undefined}
      style="width: min({width}px, 94vw)"
      transition:fly={{ x: 64, opacity: 0.4, duration: app.dur(340), easing: cubicOut }}
    >
      <header class="drawer-head">
        <div class="drawer-titles">
          <h2>{title}</h2>
          {#if subtitle}<p class="muted drawer-sub">{subtitle}</p>{/if}
        </div>
        <div class="drawer-extra">
          {#if headerExtra}{@render headerExtra()}{/if}
          <button class="btn btn-ghost btn-icon" type="button" onclick={close} aria-label={t.common.close}>
            <X size={18} />
          </button>
        </div>
      </header>
      <div class="drawer-body">
        {@render children()}
      </div>
      {#if footer}
        <footer class="drawer-foot">{@render footer()}</footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .drawer-layer {
    position: fixed;
    inset: 0;
    z-index: 65;
  }
  .drawer-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    background: var(--overlay);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    border-radius: 0;
    cursor: default;
  }
  .drawer-panel {
    position: absolute;
    top: 0;
    right: 0;
    bottom: 0;
    display: flex;
    flex-direction: column;
    background: linear-gradient(180deg, var(--surface-1), var(--surface-0));
    border-left: 1px solid var(--border-strong);
    box-shadow: -30px 0 80px -30px rgba(0, 0, 0, 0.7);
  }
  .drawer-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 22px 22px 16px;
    border-bottom: 1px solid var(--border);
  }
  .drawer-titles {
    min-width: 0;
  }
  .drawer-sub {
    margin-top: 4px;
    font-size: 13px;
  }
  .drawer-extra {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }
  .drawer-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
    padding: 20px 22px 28px;
  }
  .drawer-foot {
    padding: 14px 22px;
    border-top: 1px solid var(--border);
    background: var(--surface-inset);
  }
</style>
