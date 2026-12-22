<script lang="ts">
  import { Play, Square, Loader2, Rocket, CircleStop } from 'lucide-svelte';
  import type { Instance } from '../api/types';
  import { app } from '../stores/app.svelte';
  import { toasts } from '../stores/toasts.svelte';
  import { fmt, t } from '../i18n';
  import ProgressRing from './ProgressRing.svelte';

  let {
    instance,
    quickPlay = null,
    size = 'md',
  }: { instance: Instance; quickPlay?: string | null; size?: 'hero' | 'md' | 'sm' } = $props();

  const phase = $derived(app.phases[instance.id] ?? 'idle');
  const taskId = $derived(app.launchTask[instance.id] ?? null);
  const bedrock = $derived(instance.edition === 'bedrock');
  const progress = $derived(app.progressFor(taskId));
  const fraction = $derived(progress ? Math.max(0.04, Math.min(1, progress.fraction)) : 0);
  const busy = $derived(
    phase === 'preparing' || phase === 'downloading' || phase === 'installingLoader' || phase === 'launching'
  );
  const running = $derived(phase === 'running');
  const label = $derived.by(() => {
    switch (phase) {
      case 'preparing':
        return t.play.preparing;
      case 'downloading':
        return fmt(t.play.downloading, { percent: Math.round(fraction * 100) });
      case 'installingLoader':
        return t.play.installingLoader;
      case 'launching':
        return t.play.launching;
      case 'running':
        return t.play.running;
      case 'stopping':
        return t.play.stopping;
      default:
        return t.play.idle;
    }
  });

  function onClick() {
    if (bedrock && running) {
      toasts.info(t.play.bedrockCloseHint);
      return;
    }
    if (phase === 'idle') {
      const opts = quickPlay ? { quickPlay } : undefined;
      void app.launch(instance.id, opts);
    } else if (running) {
      void app.stop(instance.id);
    } else if (busy) {
      void app.stop(instance.id);
    }
  }
</script>

<button
  type="button"
  class="play-btn play-{size} phase-{phase}"
  onclick={onClick}
  disabled={phase === 'stopping'}
  aria-label="{label} — {instance.name}"
  title={bedrock && running ? t.play.bedrockCloseHint : running ? t.play.stop : busy ? t.common.cancel : t.play.play}
>
  {#if phase === 'downloading'}
    <span class="play-fill" style="--value:{fraction}" aria-hidden="true"></span>
  {/if}
  <span class="play-icon" aria-hidden="true">
    {#if running}
      <span class="pulse-ring"></span>
      <Square size={size === 'hero' ? 18 : 14} fill="currentColor" />
    {:else if phase === 'launching'}
      <Rocket size={size === 'hero' ? 19 : 15} />
    {:else if phase === 'stopping'}
      <CircleStop size={size === 'hero' ? 19 : 15} />
    {:else if busy}
      <ProgressRing value={fraction} size={size === 'hero' ? 22 : 17} stroke={2.4} />
    {:else}
      <Play size={size === 'hero' ? 20 : 15} fill="currentColor" />
    {/if}
  </span>
  <span class="play-label">{label}</span>
  {#if running}
    <span class="eq" aria-hidden="true"><i></i><i></i><i></i></span>
  {/if}
  {#if busy && size !== 'sm'}
    <Loader2 class="play-mini-spin spin" size={13} aria-hidden="true" />
  {/if}
</button>

<style>
  .play-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    border-radius: var(--radius-full);
    font-weight: 700;
    letter-spacing: 0.01em;
    white-space: nowrap;
    overflow: hidden;
    isolation: isolate;
    user-select: none;
    background: var(--grad-accent);
    color: var(--accent-contrast);
    box-shadow:
      var(--shadow-glow),
      inset 0 1px 0 rgba(255, 255, 255, 0.24);
    transition:
      transform var(--dur-fast) var(--ease-spring),
      background-color var(--dur-base) var(--ease-out),
      color var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out),
      border-color var(--dur-base) var(--ease-out);
  }
  .play-btn:hover:not(:disabled) {
    transform: translate3d(0, -1.5px, 0);
    filter: brightness(1.06);
  }
  .play-btn:active:not(:disabled) {
    transform: scale(0.97);
  }
  .play-btn:disabled {
    cursor: progress;
    opacity: 0.85;
  }
  .play-md {
    height: 40px;
    padding: 0 18px 0 14px;
    min-width: 116px;
    font-size: 14px;
  }
  .play-sm {
    height: 32px;
    padding: 0 13px 0 10px;
    min-width: 78px;
    font-size: 12.5px;
    gap: 6px;
  }
  .play-hero {
    height: 54px;
    padding: 0 26px 0 20px;
    min-width: 188px;
    font-size: 16.5px;
    gap: 11px;
  }
  .play-icon {
    display: grid;
    place-items: center;
    position: relative;
    flex: none;
  }
  .play-label {
    position: relative;
    z-index: 1;
  }

  /* Downloading: the button itself fills with progress */
  .phase-downloading,
  .phase-preparing,
  .phase-installingLoader,
  .phase-launching {
    box-shadow:
      0 0 0 1px color-mix(in srgb, var(--accent) 55%, transparent),
      0 10px 34px -14px color-mix(in srgb, var(--accent) 60%, transparent);
  }
  .play-fill {
    position: absolute;
    inset: 0;
    z-index: 0;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.28), rgba(255, 255, 255, 0.16));
    transform-origin: left center;
    transform: scaleX(var(--value, 0));
    transition: transform var(--dur-base) linear;
  }
  .phase-downloading,
  .phase-preparing,
  .phase-installingLoader,
  .phase-launching {
    background: color-mix(in srgb, var(--accent) 34%, var(--surface-2));
    color: var(--text);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--accent) 45%, transparent),
      0 10px 30px -16px color-mix(in srgb, var(--accent) 55%, transparent);
  }
  .phase-launching {
    background: var(--grad-accent);
    color: var(--accent-contrast);
  }

  /* Running: calm outline with pulsing indicator */
  .phase-running {
    background: var(--surface-2);
    color: var(--text);
    box-shadow:
      inset 0 0 0 1px color-mix(in srgb, var(--success) 45%, transparent),
      0 8px 26px -16px color-mix(in srgb, var(--success) 60%, transparent);
  }
  .phase-running .play-icon {
    color: var(--success);
  }
  .pulse-ring {
    position: absolute;
    inset: -7px;
    border-radius: 50%;
    border: 2px solid var(--success);
    animation: pulse-ring 1.8s var(--ease-out) infinite;
  }
  .phase-stopping {
    background: var(--surface-2);
    color: var(--text-2);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
  .play-mini-spin {
    opacity: 0.75;
    position: relative;
    z-index: 1;
  }
  .eq {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
    position: relative;
    z-index: 1;
    margin-left: 1px;
  }
  .eq i {
    display: block;
    width: 2.5px;
    height: 100%;
    border-radius: 2px;
    background: var(--success);
    transform-origin: center bottom;
    animation: eq-bounce 1s ease-in-out infinite;
  }
  .eq i:nth-child(2) {
    animation-delay: 0.18s;
  }
  .eq i:nth-child(3) {
    animation-delay: 0.36s;
  }
  @keyframes eq-bounce {
    0%,
    100% {
      transform: scaleY(0.35);
    }
    50% {
      transform: scaleY(1);
    }
  }
</style>
