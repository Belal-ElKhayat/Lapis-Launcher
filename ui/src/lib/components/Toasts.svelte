<script lang="ts">
  import { flip } from 'svelte/animate';
  import { fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { CheckCircle2, Info, TriangleAlert, XCircle, X, Copy } from 'lucide-svelte';
  import { toasts, type Toast } from '../stores/toasts.svelte';
  import { app } from '../stores/app.svelte';
  import { copyText } from '../api/ipc';
  import { t } from '../i18n';

  function icons(kind: Toast['kind']) {
    switch (kind) {
      case 'success':
        return CheckCircle2;
      case 'error':
        return XCircle;
      case 'warning':
        return TriangleAlert;
      default:
        return Info;
    }
  }

  async function copyDetails(toast: Toast) {
    const details = `${toast.title}\n${toast.message ?? ''}\n\n${toast.details ?? ''}`.trim();
    await copyText(details);
  }
</script>

<div class="toast-host" aria-live="polite" aria-atomic="false">
  {#each toasts.items as toast (toast.id)}
    {@const Icon = icons(toast.kind)}
    <div
      class="toast toast-{toast.kind}"
      role={toast.kind === 'error' ? 'alert' : 'status'}
      animate:flip={{ duration: app.dur(220) }}
      transition:fly={{ x: 44, y: -6, duration: app.dur(300), easing: cubicOut }}
    >
      <div class="toast-icon"><Icon size={18} /></div>
      <div class="toast-copy">
        <p class="toast-title">{toast.title}</p>
        {#if toast.message}<p class="toast-message">{toast.message}</p>{/if}
        {#if toast.details}
          <button class="toast-copy-btn" type="button" onclick={() => copyDetails(toast)}>
            <Copy size={12} /> {t.common.details}
          </button>
        {/if}
        {#if toast.action && toast.actionLabel}
          <button
            class="toast-action"
            type="button"
            onclick={() => {
              toast.action?.();
              toasts.dismiss(toast.id);
            }}>{toast.actionLabel}</button
          >
        {/if}
      </div>
      <button
        class="toast-close"
        type="button"
        aria-label={t.common.close}
        onclick={() => toasts.dismiss(toast.id)}
      >
        <X size={14} />
      </button>
    </div>
  {/each}
</div>

<style>
  .toast-host {
    position: fixed;
    top: 18px;
    right: 18px;
    z-index: 90;
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: min(360px, calc(100vw - 36px));
    pointer-events: none;
  }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 12px 12px 14px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--surface-1) 92%, transparent);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-2);
    position: relative;
    overflow: hidden;
  }
  .toast::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 3px;
    background: var(--accent);
  }
  .toast-success::before {
    background: var(--success);
  }
  .toast-error::before {
    background: var(--danger);
  }
  .toast-warning::before {
    background: var(--warning);
  }
  .toast-icon {
    flex: none;
    margin-top: 1px;
    color: var(--accent-2);
    display: grid;
    place-items: center;
  }
  .toast-success .toast-icon {
    color: var(--success);
  }
  .toast-error .toast-icon {
    color: var(--danger);
  }
  .toast-warning .toast-icon {
    color: var(--warning);
  }
  .toast-copy {
    flex: 1;
    min-width: 0;
  }
  .toast-title {
    font-weight: 600;
    font-size: 13.5px;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .toast-message {
    margin-top: 2px;
    font-size: 12.5px;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .toast-copy-btn,
  .toast-action {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-top: 7px;
    margin-right: 8px;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent-2);
    padding: 3px 8px;
    border-radius: 6px;
    background: var(--accent-soft);
  }
  .toast-close {
    flex: none;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--text-muted);
  }
  .toast-close:hover {
    background: var(--surface-2);
    color: var(--text);
  }
</style>
