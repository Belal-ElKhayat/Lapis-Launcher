<script lang="ts">
  import { ChevronRight, Clock, Play, Settings2, Star, Square, GripVertical } from 'lucide-svelte';
  import type { Instance } from '../api/types';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { accentFor, bannerGradient, heroGlow, instanceKindLabel, timeAgo } from '../format';
  import { t } from '../i18n';

  let {
    instance,
    index = 0,
    view = 'grid',
    draggable = false,
    onDragStart,
    onDropOn,
    onDragEnd,
  }: {
    instance: Instance;
    index?: number;
    view?: 'grid' | 'list' | 'compact';
    draggable?: boolean;
    onDragStart?: (id: string) => void;
    onDropOn?: (id: string) => void;
    onDragEnd?: () => void;
  } = $props();

  const accent = $derived(accentFor(instance));
  const phase = $derived(app.phases[instance.id] ?? 'idle');
  const running = $derived(phase === 'running');
  let dragOver = $state(false);

  function open() {
    router.navigate({ name: 'instance', id: instance.id });
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      open();
    }
  }

  function play(e: MouseEvent) {
    e.stopPropagation();
    if (phase === 'idle') void app.launch(instance.id);
    else if (running) void app.stop(instance.id);
  }

  function playState(e: MouseEvent) {
    e.stopPropagation();
    void app.launch(instance.id);
  }

  function edit(e: MouseEvent) {
    e.stopPropagation();
    router.navigate({ name: 'instance', id: instance.id, tab: 'settings' });
  }

  async function toggleFavorite(e: MouseEvent) {
    e.stopPropagation();
    await app.saveInstance({ ...instance, favorite: !instance.favorite });
  }
</script>

{#if view === 'compact'}
  <button
    type="button"
    class="compact-card card-interactive"
    class:running
    onclick={open}
    style="--accent-inst:{accent}"
  >
    <span class="compact-art" style="background: {bannerGradient(accent)}">
      <span class="compact-icon">{instance.icon ?? '◆'}</span>
    </span>
    <span class="compact-copy">
      <span class="compact-name">{instance.name}</span>
      <span class="compact-meta muted">{instance.mcVersion} · {instanceKindLabel(instance)}</span>
    </span>
    {#if running}
      <span class="compact-live" aria-label={t.play.running}><i></i><i></i><i></i></span>
    {:else}
      <span class="compact-play" aria-hidden="true"><ChevronRight size={15} /></span>
    {/if}
  </button>
{:else if view === 'list'}
  <div
    class="list-card card-interactive"
    class:drag-over={dragOver}
    class:running
    role="button"
    tabindex="0"
    draggable={draggable}
    ondragstart={() => onDragStart?.(instance.id)}
    ondragover={(e) => {
      if (!draggable) return;
      e.preventDefault();
      dragOver = true;
    }}
    ondragleave={() => (dragOver = false)}
    ondrop={(e) => {
      e.preventDefault();
      dragOver = false;
      onDropOn?.(instance.id);
    }}
    ondragend={() => onDragEnd?.()}
    onclick={open}
    onkeydown={onKeydown}
    style="--accent-inst:{accent}"
  >
    <span class="list-art" style="background: {bannerGradient(accent)}">{instance.icon ?? '◆'}</span>
    <div class="list-main">
      <div class="list-title">
        <span class="name">{instance.name}</span>
        {#if instance.favorite}<Star size={13} fill="var(--gold)" color="var(--gold)" />{/if}
      </div>
      <div class="list-meta muted">
        <span class="badge">{instanceKindLabel(instance)}</span>
        <span>{instance.mcVersion}</span>
        <span class="dot">·</span>
        <span>{instance.lastPlayedAt ? timeAgo(instance.lastPlayedAt) : t.time.never}</span>
      </div>
    </div>
    <div class="list-actions">
      <button
        type="button"
        class="btn btn-secondary btn-icon"
        onclick={edit}
        aria-label={t.library.edit}
        title={t.library.edit}
      >
        <Settings2 size={16} />
      </button>
      <button
        type="button"
        class="btn btn-icon {running ? 'btn-outline' : 'btn-primary'}"
        onclick={running ? play : playState}
        aria-label={running ? t.play.stop : t.play.play}
        title={running ? t.play.stop : t.play.play}
      >
        {#if running}<Square size={14} fill="currentColor" />{:else}<Play size={15} fill="currentColor" />{/if}
      </button>
    </div>
  </div>
{:else}
  <div
    class="grid-card card-interactive stagger-item"
    class:drag-over={dragOver}
    class:running
    style="--i:{index}; --accent-inst:{accent}"
    role="button"
    tabindex="0"
    draggable={draggable}
    aria-label={instance.name}
    ondragstart={() => onDragStart?.(instance.id)}
    ondragover={(e) => {
      if (!draggable) return;
      e.preventDefault();
      dragOver = true;
    }}
    ondragleave={() => (dragOver = false)}
    ondrop={(e) => {
      e.preventDefault();
      dragOver = false;
      onDropOn?.(instance.id);
    }}
    ondragend={() => onDragEnd?.()}
    onclick={open}
    onkeydown={onKeydown}
  >
    <div class="banner" style="background: {heroGlow(accent)}, {bannerGradient(accent)}">
      <div class="banner-grid" aria-hidden="true"></div>
      <span class="watermark" aria-hidden="true">{instance.icon ?? '◆'}</span>
      <span class="badge badge-on-banner">{instanceKindLabel(instance)}</span>
      <div class="banner-top">
        {#if draggable}
          <span class="drag-handle" aria-hidden="true"><GripVertical size={14} /></span>
        {/if}
        <button
          type="button"
          class="icon-chip fav"
          class:faved={instance.favorite}
          onclick={toggleFavorite}
          aria-label={instance.favorite ? t.library.unfavorite : t.library.favorite}
          aria-pressed={instance.favorite}
          title={instance.favorite ? t.library.unfavorite : t.library.favorite}
        >
          <Star size={15} fill={instance.favorite ? 'currentColor' : 'none'} />
        </button>
      </div>
      <span class="banner-icon" aria-hidden="true">{instance.icon ?? '◆'}</span>
      {#if running}
        <span class="running-pill"><i class="live-dot"></i>{t.play.running}</span>
      {:else}
        <button
          type="button"
          class="quick-play"
          onclick={play}
          aria-label="{t.library.play} {instance.name}"
          title={t.library.play}
        >
          <Play size={16} fill="currentColor" />
        </button>
      {/if}
    </div>
    <div class="grid-body">
      <div class="grid-title">
        <h3>{instance.name}</h3>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          onclick={edit}
          aria-label={t.library.edit}
          title={t.library.edit}
        >
          <Settings2 size={15} />
        </button>
      </div>
      <div class="grid-meta muted">
        <span class="ver">{instance.mcVersion}</span>
        <span class="sep"></span>
        <Clock size={12} />
        <span>{instance.lastPlayedAt ? timeAgo(instance.lastPlayedAt) : t.time.never}</span>
      </div>
      {#if instance.favorite || instance.group}
        <div class="grid-foot">
          {#if instance.group}<span class="tag-pill">{instance.group}</span>{/if}
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  /* ---- grid card ---- */
  .grid-card {
    position: relative;
    display: flex;
    flex-direction: column;
    border-radius: var(--radius-lg);
    background: linear-gradient(180deg, var(--surface-1), var(--surface-0));
    border: 1px solid var(--border);
    box-shadow: var(--shadow-1);
    overflow: hidden;
    cursor: pointer;
    outline: none;
  }
  .grid-card:focus-visible {
    outline: 2px solid var(--accent-2);
    outline-offset: 2px;
  }
  .grid-card.running {
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
  }
  .grid-card.drag-over {
    border-color: var(--accent-2);
    box-shadow: 0 0 0 3px var(--accent-soft), var(--shadow-2);
  }
  .banner {
    position: relative;
    height: 112px;
    overflow: hidden;
  }
  .banner-grid {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(rgba(255, 255, 255, 0.07) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.07) 1px, transparent 1px);
    background-size: 28px 28px;
    mask-image: linear-gradient(160deg, rgba(0, 0, 0, 0.8), transparent 70%);
    -webkit-mask-image: linear-gradient(160deg, rgba(0, 0, 0, 0.8), transparent 70%);
    opacity: 0.6;
  }
  .watermark {
    position: absolute;
    right: 14px;
    bottom: -18px;
    font-size: 96px;
    line-height: 1;
    opacity: 0.16;
    filter: saturate(0.6);
    transform: rotate(-8deg);
    pointer-events: none;
    user-select: none;
  }
  .badge-on-banner {
    position: absolute;
    left: 12px;
    bottom: 12px;
    background: rgba(6, 10, 23, 0.42);
    color: rgba(255, 255, 255, 0.92);
    border-color: rgba(255, 255, 255, 0.18);
    backdrop-filter: blur(8px);
  }
  .banner-top {
    position: absolute;
    top: 9px;
    left: 9px;
    right: 9px;
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 6px;
  }
  .drag-handle {
    margin-right: auto;
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 8px;
    color: rgba(255, 255, 255, 0.75);
    background: rgba(6, 10, 23, 0.35);
    cursor: grab;
  }
  .icon-chip {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    color: rgba(255, 255, 255, 0.85);
    background: rgba(6, 10, 23, 0.35);
    backdrop-filter: blur(8px);
    border: 1px solid rgba(255, 255, 255, 0.1);
    transition:
      transform var(--dur-fast) var(--ease-spring),
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .icon-chip:hover {
    transform: scale(1.08);
    background: rgba(6, 10, 23, 0.55);
  }
  .icon-chip.faved {
    color: var(--gold);
  }
  .banner-icon {
    position: absolute;
    left: 14px;
    top: 12px;
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    font-size: 28px;
    border-radius: 16px;
    background: rgba(6, 10, 23, 0.28);
    border: 1px solid rgba(255, 255, 255, 0.16);
    backdrop-filter: blur(6px);
    box-shadow: 0 10px 24px -12px rgba(0, 0, 0, 0.5);
    transition: transform var(--dur-base) var(--ease-spring);
  }
  .grid-card:hover .banner-icon {
    transform: scale(1.07) rotate(-3deg);
  }
  .quick-play {
    position: absolute;
    right: 12px;
    bottom: 10px;
    width: 38px;
    height: 38px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: #fff;
    color: #16308f;
    box-shadow: 0 8px 20px -6px rgba(0, 0, 0, 0.5);
    opacity: 0;
    transform: translateY(6px) scale(0.9);
    transition:
      opacity var(--dur-base) var(--ease-out),
      transform var(--dur-base) var(--ease-spring);
  }
  .grid-card:hover .quick-play,
  .grid-card:focus-within .quick-play {
    opacity: 1;
    transform: none;
  }
  .quick-play:hover {
    background: var(--gold-2);
  }
  .quick-play:active {
    transform: scale(0.92);
  }
  .running-pill {
    position: absolute;
    right: 10px;
    bottom: 10px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 10px;
    border-radius: 999px;
    background: rgba(6, 10, 23, 0.55);
    color: #fff;
    font-size: 11.5px;
    font-weight: 600;
    backdrop-filter: blur(8px);
    border: 1px solid rgba(62, 207, 142, 0.5);
  }
  .live-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
    box-shadow: 0 0 0 0 rgba(62, 207, 142, 0.6);
    animation: live-pulse 1.6s ease-out infinite;
  }
  @keyframes live-pulse {
    0% {
      box-shadow: 0 0 0 0 rgba(62, 207, 142, 0.65);
    }
    70% {
      box-shadow: 0 0 0 7px rgba(62, 207, 142, 0);
    }
    100% {
      box-shadow: 0 0 0 0 rgba(62, 207, 142, 0);
    }
  }
  .grid-body {
    padding: 13px 14px 14px 16px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .grid-title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    min-width: 0;
  }
  .grid-title h3 {
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .grid-title .btn-icon {
    opacity: 0;
    transition: opacity var(--dur-fast) var(--ease-out);
  }
  .grid-card:hover .grid-title .btn-icon,
  .grid-card:focus-within .grid-title .btn-icon {
    opacity: 1;
  }
  .grid-meta {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    min-width: 0;
  }
  .grid-meta .ver {
    color: var(--text-2);
    font-weight: 500;
  }
  .grid-meta .sep {
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: var(--text-muted);
    flex: none;
  }
  .grid-foot {
    display: flex;
    gap: 6px;
    margin-top: 2px;
  }
  .tag-pill {
    font-size: 11px;
    font-weight: 600;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-2);
    border: 1px solid var(--border);
  }

  /* ---- list row ---- */
  .list-card {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
    cursor: pointer;
    outline: none;
  }
  .list-card:focus-visible {
    outline: 2px solid var(--accent-2);
    outline-offset: 2px;
  }
  .list-card.drag-over {
    border-color: var(--accent-2);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  .list-art {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: 13px;
    display: grid;
    place-items: center;
    font-size: 22px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .list-main {
    flex: 1;
    min-width: 0;
  }
  .list-title {
    display: flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    font-size: 14px;
  }
  .list-title .name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .list-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 3px;
    font-size: 12px;
  }
  .list-meta .dot {
    opacity: 0.6;
  }
  .list-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: none;
  }

  /* ---- compact card (Home quick switch) ---- */
  .compact-card {
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 9px 12px 9px 9px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
    text-align: left;
    cursor: pointer;
    min-width: 0;
    flex: 1;
  }
  .compact-card.running {
    border-color: color-mix(in srgb, var(--success) 45%, transparent);
  }
  .compact-art {
    width: 42px;
    height: 42px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    font-size: 20px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .compact-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 1;
  }
  .compact-name {
    font-weight: 600;
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .compact-meta {
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .compact-play {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-2);
    transition: transform var(--dur-fast) var(--ease-spring);
  }
  .compact-card:hover .compact-play {
    transform: scale(1.1);
  }
  .compact-live {
    display: inline-flex;
    align-items: flex-end;
    gap: 2px;
    height: 12px;
    margin-right: 4px;
  }
  .compact-live i {
    width: 2.5px;
    height: 100%;
    border-radius: 2px;
    background: var(--success);
    animation: compact-eq 1s ease-in-out infinite;
  }
  .compact-live i:nth-child(2) {
    animation-delay: 0.15s;
  }
  .compact-live i:nth-child(3) {
    animation-delay: 0.3s;
  }
  @keyframes compact-eq {
    0%,
    100% {
      transform: scaleY(0.35);
    }
    50% {
      transform: scaleY(1);
    }
  }
</style>
