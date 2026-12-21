<script lang="ts">
  import type { Snippet } from 'svelte';
  import { fade, scale } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { X } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { t } from '../i18n';

  let {
    open = $bindable(false),
    title = '',
    subtitle = '',
    size = 'md',
    onClose,
    children,
    footer,
    closeLabel,
  }: {
    open?: boolean;
    title?: string;
    subtitle?: string;
    size?: 'sm' | 'md' | 'lg' | 'xl';
    onClose?: () => void;
    children: Snippet;
    footer?: Snippet;
    closeLabel?: string;
  } = $props();

  let panelEl: HTMLDivElement | undefined = $state();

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

  $effect(() => {
    if (open) {
      const id = setTimeout(() => panelEl?.focus(), 30);
      return () => clearTimeout(id);
    }
  });
</script>

<svelte:window onkeydown={onKeydown} />

{#if open}
  <div class="modal-layer">
    <button
      class="modal-backdrop"
      type="button"
      aria-label={closeLabel ?? t.common.close}
      tabindex="-1"
      onclick={close}
      transition:fade={{ duration: app.dur(180) }}
    ></button>
    <div
      bind:this={panelEl}
      class="modal-panel modal-{size}"
      role="dialog"
      aria-modal="true"
      aria-label={title || undefined}
      tabindex="-1"
      transition:scale={{ duration: app.dur(280), start: 0.93, opacity: 0, easing: cubicOut }}
    >
      {#if title}
        <header class="modal-head">
          <div class="modal-titles">
            <h2>{title}</h2>
            {#if subtitle}<p class="muted modal-sub">{subtitle}</p>{/if}
          </div>
          <button class="btn btn-ghost btn-icon" type="button" onclick={close} aria-label={t.common.close}>
            <X size={18} />
          </button>
        </header>
      {/if}
      <div class="modal-body">
        {@render children()}
      </div>
      {#if footer}
        <footer class="modal-foot">{@render footer()}</footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .modal-layer {
    position: fixed;
    inset: 0;
    z-index: 70;
    display: grid;
    place-items: center;
    padding: 24px;
  }
  .modal-backdrop {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    background: var(--overlay);
    backdrop-filter: blur(10px) saturate(1.1);
    -webkit-backdrop-filter: blur(10px) saturate(1.1);
    cursor: default;
    border-radius: 0;
  }
  .modal-panel {
    position: relative;
    display: flex;
    flex-direction: column;
    width: 100%;
    max-height: calc(100vh - 48px);
    background: linear-gradient(180deg, var(--surface-1), var(--surface-0));
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-xl);
    box-shadow: var(--shadow-2);
    outline: none;
    overflow: hidden;
  }
  .modal-sm {
    max-width: 420px;
  }
  .modal-md {
    max-width: 560px;
  }
  .modal-lg {
    max-width: 760px;
  }
  .modal-xl {
    max-width: 960px;
  }
  .modal-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    padding: 22px 24px 14px;
  }
  .modal-titles {
    min-width: 0;
  }
  .modal-sub {
    margin-top: 4px;
    font-size: 13px;
  }
  .modal-body {
    padding: 4px 24px 24px;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  .modal-foot {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
    padding: 16px 24px;
    border-top: 1px solid var(--border);
    background: var(--surface-inset);
  }
</style>
