<script lang="ts">
  import {
    FolderOpen,
    Palette,
    Globe,
    Camera,
    Play,
    Image as ImageIcon,
    Sparkles,
    RefreshCw,
  } from 'lucide-svelte';
  import { app } from '../../stores/app.svelte';
  import { router } from '../../stores/router.svelte';
  import { t, fmt } from '../../i18n';
  import {
    formatBytes,
    formatDateTime,
    itemIconGradient,
    timeAgo,
    errorMessage,
  } from '../../format';
  import { toasts } from '../../stores/toasts.svelte';
  import EmptyState from '../../components/EmptyState.svelte';
  import { listInstanceFiles, openInstanceFolder } from '../../api/instances';
  import type { DirEntryInfo } from '../../api/types';

  let {
    instanceId,
    folder,
    mode,
  }: { instanceId: string; folder: string; mode: 'packs' | 'worlds' | 'screenshots' } = $props();

  let entries = $state<DirEntryInfo[]>([]);
  let loading = $state(true);

  async function load() {
    try {
      entries = await listInstanceFiles(instanceId, folder);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e));
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const deps = [instanceId, folder, app.revisions.files];
    loading = true;
    if (deps.length > 0) void load();
  });

  const title = $derived(
    mode === 'packs'
      ? t.instance.packs.title
      : mode === 'worlds'
        ? t.instance.worlds.title
        : t.instance.screenshots.title
  );

  const openLabel = $derived(
    mode === 'packs'
      ? t.instance.packs.openFolder
      : mode === 'worlds'
        ? t.instance.worlds.openFolder
        : t.instance.screenshots.openFolder
  );

  const emptyTitle = $derived(
    mode === 'packs' ? t.instance.packs.empty : mode === 'worlds' ? t.instance.worlds.empty : t.instance.screenshots.empty
  );

  const emptyText = $derived(
    mode === 'packs'
      ? t.instance.packs.emptyText
      : mode === 'worlds'
        ? t.instance.worlds.emptyText
        : t.instance.screenshots.emptyText
  );

  async function openFolder() {
    try {
      await openInstanceFolder(instanceId);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e));
    }
  }

  function playWorld(name: string) {
    void app.launch(instanceId, { quickPlay: `singleplayer:${name}` });
  }

  function browsePacks() {
    router.navigate({ name: 'discover', instanceId, type: 'resourcepack' });
  }
</script>

<div class="files">
  <div class="files-head">
    <div class="files-title">
      <h2>{title}</h2>
      {#if !loading}<span class="badge">{entries.length}</span>{/if}
    </div>
    <div class="files-actions">
      {#if mode === 'packs'}
        <button type="button" class="btn btn-primary btn-sm" onclick={browsePacks}>
          <Sparkles size={14} /> {t.instance.packs.browse}
        </button>
      {/if}
      <button type="button" class="btn btn-secondary btn-sm" onclick={openFolder}>
        <FolderOpen size={14} /> {openLabel}
      </button>
    </div>
  </div>

  {#if loading}
    <div class="files-grid">
      {#each [0, 1, 2] as i (i)}
        <div class="skeleton" style="height:118px;border-radius:18px"></div>
      {/each}
    </div>
  {:else if entries.length === 0}
    <EmptyState
      icon={mode === 'packs' ? Palette : mode === 'worlds' ? Globe : Camera}
      title={emptyTitle}
      text={emptyText}
    >
      {#if mode === 'packs'}
        <button type="button" class="btn btn-primary" onclick={browsePacks}>
          <Sparkles size={15} /> {t.instance.packs.browse}
        </button>
      {/if}
      <button type="button" class="btn btn-secondary" onclick={openFolder}>
        <FolderOpen size={15} /> {openLabel}
      </button>
    </EmptyState>
  {:else if mode === 'screenshots'}
    <ul class="shot-list">
      {#each entries as entry, i (entry.name)}
        <li class="shot-row stagger-item" style="--i:{i}">
          <span
            class="shot-art"
            style="background: {itemIconGradient(entry.name)}"
            aria-hidden="true"
          ><ImageIcon size={20} /></span>
          <div class="shot-copy">
            <p class="shot-name">{entry.name}</p>
            <p class="muted shot-meta">
              {formatBytes(entry.size)} · {entry.modifiedMs ? formatDateTime(entry.modifiedMs) : '—'}
            </p>
          </div>
        </li>
      {/each}
    </ul>
    <p class="muted foot-note"><RefreshCw size={12} /> {t.instance.screenshots.emptyText}</p>
  {:else}
    <div class="files-grid">
      {#each entries as entry, i (entry.name)}
        {@const label = mode === 'packs' ? entry.name.replace(/\.zip$/i, '') : entry.name}
        <article class="file-card card-interactive stagger-item" style="--i:{i}">
          <div class="file-art" style="background: {itemIconGradient(entry.name)}">
            <span class="file-art-glyph">{label.charAt(0).toUpperCase()}</span>
            <span class="file-art-icon">
              {#if mode === 'packs'}<Palette size={15} />{:else}<Globe size={15} />{/if}
            </span>
          </div>
          <div class="file-body">
            <h3 class="file-name" title={label}>{label}</h3>
            <p class="muted file-meta">
              {#if mode === 'packs'}
                {formatBytes(entry.size)} · {entry.modifiedMs ? timeAgo(new Date(entry.modifiedMs).toISOString()) : '—'}
              {:else}
                {entry.modifiedMs ? fmt(t.instance.worlds.modified, { when: timeAgo(new Date(entry.modifiedMs).toISOString()) }) : '—'}
              {/if}
            </p>
            {#if mode === 'worlds'}
              <button type="button" class="btn btn-primary btn-sm file-play" onclick={() => playWorld(entry.name)}>
                <Play size={13} fill="currentColor" /> {t.instance.worlds.playWorld}
              </button>
            {/if}
          </div>
        </article>
      {/each}
    </div>
  {/if}
</div>

<style>
  .files-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
    margin-bottom: 16px;
  }
  .files-title {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .files-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .files-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 14px;
  }
  .file-card {
    border-radius: var(--radius-lg);
    overflow: hidden;
    background: linear-gradient(180deg, var(--surface-1), var(--surface-0));
    border: 1px solid var(--border);
    box-shadow: var(--shadow-1);
    display: flex;
    flex-direction: column;
  }
  .file-art {
    position: relative;
    height: 84px;
    display: grid;
    place-items: center;
    overflow: hidden;
  }
  .file-art::after {
    content: '';
    position: absolute;
    inset: 0;
    background:
      radial-gradient(160px 80px at 80% 0%, rgba(255, 255, 255, 0.28), transparent 70%),
      linear-gradient(rgba(255, 255, 255, 0.07) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.07) 1px, transparent 1px);
    background-size:
      auto,
      24px 24px,
      24px 24px;
  }
  .file-art-glyph {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 44px;
    color: rgba(255, 255, 255, 0.9);
    text-shadow: 0 6px 18px rgba(0, 0, 0, 0.35);
    transform: rotate(-4deg);
  }
  .file-art-icon {
    position: absolute;
    top: 9px;
    left: 9px;
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 8px;
    background: rgba(6, 10, 23, 0.34);
    color: #fff;
    border: 1px solid rgba(255, 255, 255, 0.16);
  }
  .file-body {
    padding: 12px 14px 14px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .file-name {
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file-meta {
    font-size: 12px;
  }
  .file-play {
    margin-top: 9px;
    align-self: flex-start;
  }
  .shot-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .shot-row {
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
  }
  .shot-art {
    width: 56px;
    height: 40px;
    flex: none;
    border-radius: 8px;
    display: grid;
    place-items: center;
    color: rgba(255, 255, 255, 0.92);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16);
  }
  .shot-copy {
    min-width: 0;
  }
  .shot-name {
    font-weight: 600;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .shot-meta {
    font-size: 12px;
    margin-top: 2px;
  }
  .foot-note {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-top: 14px;
    font-size: 12px;
  }
</style>
