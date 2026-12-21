<script lang="ts">
  import {
    Plus,
    Search,
    LayoutGrid,
    List as ListIcon,
    Upload,
    PackageOpen,
    FolderInput,
    FileArchive,
    X,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t, fmt } from '../i18n';
  import { errorDetails, errorMessage } from '../format';
  import { toasts } from '../stores/toasts.svelte';
  import InstanceCard from '../components/InstanceCard.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import Modal from '../components/Modal.svelte';
  import { importArchive, importPrismFolder, reorderInstances } from '../api/instances';
  import { pickFile, pickFolder } from '../api/ipc';

  type SortKey = 'manual' | 'lastPlayed' | 'name' | 'created' | 'playtime';

  let search = $state('');
  let filter = $state<'all' | 'favorites' | string>('all');
  let sort = $state<SortKey>('lastPlayed');
  let view = $state<'grid' | 'list'>('grid');
  let importOpen = $state(false);
  let importing = $state<string | null>(null);
  let dragId = $state<string | null>(null);

  const groups = $derived(
    Array.from(new Set(app.instances.map((i) => i.group).filter((g): g is string => !!g))).sort()
  );

  const filtered = $derived.by(() => {
    const q = search.trim().toLowerCase();
    let list = app.instances.filter((inst) => {
      if (q) {
        const hay = [inst.name, inst.mcVersion, inst.loader, inst.group ?? '', ...inst.tags]
          .join(' ')
          .toLowerCase();
        if (!hay.includes(q)) return false;
      }
      if (filter === 'favorites') return inst.favorite;
      if (filter !== 'all') return inst.group === filter;
      return true;
    });
    const sorted = [...list];
    switch (sort) {
      case 'name':
        sorted.sort((a, b) => a.name.localeCompare(b.name));
        break;
      case 'created':
        sorted.sort((a, b) => (b.createdAt ?? '').localeCompare(a.createdAt ?? ''));
        break;
      case 'playtime':
        sorted.sort((a, b) => b.playtimeSecs - a.playtimeSecs);
        break;
      case 'lastPlayed':
        sorted.sort((a, b) => (b.lastPlayedAt ?? '').localeCompare(a.lastPlayedAt ?? ''));
        break;
      default:
        sorted.sort((a, b) => a.sortOrder - b.sortOrder);
    }
    return sorted;
  });

  const canDrag = $derived(sort === 'manual' && filter === 'all' && !search.trim());

  const subtitle = $derived(
    app.instances.length === 1 ? t.library.subtitleOne : fmt(t.library.subtitle, { n: app.instances.length })
  );

  function onDropOn(targetId: string) {
    if (!dragId || dragId === targetId) {
      dragId = null;
      return;
    }
    const ids = app.installedInstances.map((i) => i.id);
    const from = ids.indexOf(dragId);
    const to = ids.indexOf(targetId);
    if (from < 0 || to < 0) {
      dragId = null;
      return;
    }
    ids.splice(to, 0, ids.splice(from, 1)[0]);
    // Optimistically update ordering locally.
    app.instances = app.instances.map((inst) => ({ ...inst, sortOrder: ids.indexOf(inst.id) }));
    dragId = null;
    void reorderInstances(ids).catch((e) => {
      toasts.error(t.toasts.saveError, errorMessage(e));
      void app.refreshInstances();
    });
  }

  async function doImportLapis() {
    const path = await pickFile({
      title: t.library.importLapis,
      filters: [{ name: 'Lapis export', extensions: ['zip'] }],
    });
    if (!path) return;
    importing = 'lapis';
    try {
      const inst = await importArchive(path);
      toasts.success(fmt(t.toasts.importDone, { name: inst.name }));
      importOpen = false;
      router.navigate({ name: 'instance', id: inst.id });
    } catch (e) {
      toasts.error(t.tasks.failed, errorMessage(e), errorDetails(e));
    } finally {
      importing = null;
    }
  }

  async function doImportMrpack() {
    const path = await pickFile({
      title: t.library.importMrpack,
      filters: [{ name: 'Modrinth modpack', extensions: ['mrpack'] }],
    });
    if (!path) return;
    importing = 'mrpack';
    try {
      const inst = await importArchive(path);
      toasts.success(fmt(t.toasts.importDone, { name: inst.name }));
      importOpen = false;
      router.navigate({ name: 'instance', id: inst.id });
    } catch (e) {
      toasts.error(t.tasks.failed, errorMessage(e), errorDetails(e));
    } finally {
      importing = null;
    }
  }

  async function doImportPrism() {
    const path = await pickFolder(t.library.importPrism);
    if (!path) return;
    importing = 'prism';
    try {
      const inst = await importPrismFolder(path);
      toasts.success(fmt(t.toasts.importDone, { name: inst.name }));
      importOpen = false;
      router.navigate({ name: 'instance', id: inst.id });
    } catch (e) {
      toasts.error(t.tasks.failed, errorMessage(e), errorDetails(e));
    } finally {
      importing = null;
    }
  }

  function clearFilters() {
    search = '';
    filter = 'all';
  }
</script>

<div class="screen">
  <div class="screen-inner">
    <header class="screen-header">
      <div>
        <h1>{t.library.title}</h1>
        <p class="muted lib-sub">{subtitle}</p>
      </div>
      <div class="header-actions">
        <button type="button" class="btn btn-secondary" onclick={() => (importOpen = true)}>
          <Upload size={16} /> {t.library.import}
        </button>
        <button type="button" class="btn btn-primary" onclick={() => router.navigate({ name: 'create' })}>
          <Plus size={17} /> {t.library.newInstance}
        </button>
      </div>
    </header>

    {#if app.instances.length === 0}
      <EmptyState icon={PackageOpen} title={t.library.emptyTitle} text={t.library.emptyText}>
        <button type="button" class="btn btn-primary btn-lg" onclick={() => router.navigate({ name: 'create' })}>
          <Plus size={18} /> {t.library.emptyAction}
        </button>
        <button type="button" class="btn btn-secondary btn-lg" onclick={() => (importOpen = true)}>
          <Upload size={17} /> {t.library.import}
        </button>
      </EmptyState>
    {:else}
      <div class="toolbar">
        <div class="search-box">
          <Search size={16} aria-hidden="true" />
          <input
            class="input search-input"
            type="search"
            placeholder={t.library.searchPlaceholder}
            bind:value={search}
            aria-label={t.library.searchPlaceholder}
          />
          {#if search}
            <button type="button" class="clear-search" onclick={() => (search = '')} aria-label={t.common.clear}>
              <X size={14} />
            </button>
          {/if}
        </div>
        <div class="chips no-scrollbar" role="group" aria-label={t.library.filterAll}>
          <button type="button" class="chip" class:active={filter === 'all'} aria-pressed={filter === 'all'} onclick={() => (filter = 'all')}>
            {t.library.filterAll}
          </button>
          <button
            type="button"
            class="chip"
            class:active={filter === 'favorites'}
            aria-pressed={filter === 'favorites'}
            onclick={() => (filter = 'favorites')}
          >
            ★ {t.library.filterFavorites}
          </button>
          {#each groups as group}
            <button
              type="button"
              class="chip"
              class:active={filter === group}
              aria-pressed={filter === group}
              onclick={() => (filter = group)}
            >
              {group}
            </button>
          {/each}
        </div>
        <div class="toolbar-right">
          <select class="select sort-select" bind:value={sort} aria-label={t.library.sortLastPlayed}>
            <option value="lastPlayed">{t.library.sortLastPlayed}</option>
            <option value="name">{t.library.sortName}</option>
            <option value="created">{t.library.sortCreated}</option>
            <option value="playtime">{t.library.sortPlaytime}</option>
            <option value="manual">{t.library.sortManual}</option>
          </select>
          <div class="view-toggle" role="group" aria-label={t.library.gridView}>
            <button
              type="button"
              class:active={view === 'grid'}
              aria-pressed={view === 'grid'}
              aria-label={t.library.gridView}
              title={t.library.gridView}
              onclick={() => (view = 'grid')}
            >
              <LayoutGrid size={16} />
            </button>
            <button
              type="button"
              class:active={view === 'list'}
              aria-pressed={view === 'list'}
              aria-label={t.library.listView}
              title={t.library.listView}
              onclick={() => (view = 'list')}
            >
              <ListIcon size={17} />
            </button>
          </div>
        </div>
      </div>

      {#if canDrag}
        <p class="drag-hint muted">{t.library.dragHint}</p>
      {/if}

      {#if filtered.length === 0}
        <EmptyState icon={Search} title={t.library.noResults} text={t.library.noResultsText} compact>
          <button type="button" class="btn btn-secondary" onclick={clearFilters}>{t.library.clearFilters}</button>
        </EmptyState>
      {:else if view === 'grid'}
        <div class="grid">
          {#each filtered as inst, i (inst.id)}
            <InstanceCard
              instance={inst}
              index={i}
              view="grid"
              draggable={canDrag}
              onDragStart={(id) => (dragId = id)}
              onDropOn={onDropOn}
              onDragEnd={() => (dragId = null)}
            />
          {/each}
        </div>
      {:else}
        <div class="list">
          {#each filtered as inst, i (inst.id)}
            <div class="stagger-item" style="--i:{i}">
              <InstanceCard
                instance={inst}
                index={i}
                view="list"
                draggable={canDrag}
                onDragStart={(id) => (dragId = id)}
                onDropOn={onDropOn}
                onDragEnd={() => (dragId = null)}
              />
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
</div>

<Modal bind:open={importOpen} title={t.library.importTitle} subtitle={t.library.importText} size="md">
  {#snippet children()}
    <div class="import-list">
      <button type="button" class="import-option" onclick={doImportLapis} disabled={importing !== null}>
        <span class="import-icon tone-accent"><FileArchive size={20} /></span>
        <span class="import-copy">
          <span class="import-title">{t.library.importLapis}</span>
          <span class="muted import-text">{t.library.importLapisText}</span>
        </span>
        <span class="import-go">{importing === 'lapis' ? t.common.loading : t.common.open}</span>
      </button>
      <button type="button" class="import-option" onclick={doImportMrpack} disabled={importing !== null}>
        <span class="import-icon tone-gold"><PackageOpen size={20} /></span>
        <span class="import-copy">
          <span class="import-title">{t.library.importMrpack}</span>
          <span class="muted import-text">{t.library.importMrpackText}</span>
        </span>
        <span class="import-go">{importing === 'mrpack' ? t.common.loading : t.common.open}</span>
      </button>
      <button type="button" class="import-option" onclick={doImportPrism} disabled={importing !== null}>
        <span class="import-icon tone-violet"><FolderInput size={20} /></span>
        <span class="import-copy">
          <span class="import-title">{t.library.importPrism}</span>
          <span class="muted import-text">{t.library.importPrismText}</span>
        </span>
        <span class="import-go">{importing === 'prism' ? t.common.loading : t.common.open}</span>
      </button>
    </div>
    <p class="muted import-foot">{t.library.importFoot}</p>
  {/snippet}
</Modal>

<style>
  .lib-sub {
    margin-top: 4px;
  }
  .header-actions {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-bottom: 18px;
    flex-wrap: wrap;
  }
  .search-box {
    position: relative;
    flex: 1 1 220px;
    max-width: 320px;
    min-width: 180px;
    display: flex;
    align-items: center;
  }
  .search-box > :global(svg) {
    position: absolute;
    left: 12px;
    color: var(--text-muted);
    pointer-events: none;
  }
  .search-input {
    padding-left: 36px;
    padding-right: 32px;
    height: 36px;
  }
  .search-input::-webkit-search-cancel-button {
    display: none;
  }
  .clear-search {
    position: absolute;
    right: 8px;
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--text-muted);
  }
  .clear-search:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .chips {
    display: flex;
    align-items: center;
    gap: 6px;
    flex: 1 1 auto;
    overflow-x: auto;
    padding: 2px 0;
  }
  .toolbar-right {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }
  .sort-select {
    height: 36px;
    width: auto;
    min-width: 140px;
    font-size: 13px;
    font-weight: 500;
  }
  .view-toggle {
    display: inline-flex;
    padding: 3px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
    gap: 2px;
  }
  .view-toggle button {
    width: 30px;
    height: 28px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    color: var(--text-muted);
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .view-toggle button:hover {
    color: var(--text);
  }
  .view-toggle button.active {
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .drag-hint {
    font-size: 12px;
    margin: -8px 0 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(228px, 1fr));
    gap: 18px;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .import-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .import-option {
    display: flex;
    align-items: center;
    gap: 14px;
    text-align: left;
    padding: 14px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
    transition:
      transform var(--dur-base) var(--ease-spring),
      border-color var(--dur-base) var(--ease-out),
      background-color var(--dur-base) var(--ease-out);
  }
  .import-option:hover:not(:disabled) {
    transform: translate3d(0, -2px, 0);
    border-color: var(--border-strong);
    background: var(--surface-2);
  }
  .import-option:disabled {
    opacity: 0.6;
    cursor: progress;
  }
  .import-icon {
    flex: none;
    width: 42px;
    height: 42px;
    border-radius: 13px;
    display: grid;
    place-items: center;
  }
  .tone-accent {
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .tone-gold {
    background: var(--gold-soft);
    color: var(--gold);
  }
  .tone-violet {
    background: rgba(139, 123, 255, 0.16);
    color: #b3a8ff;
  }
  .import-copy {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .import-title {
    font-weight: 600;
    font-size: 14px;
  }
  .import-text {
    font-size: 12.5px;
    line-height: 1.4;
  }
  .import-go {
    flex: none;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--accent-2);
  }
  .import-foot {
    margin-top: 14px;
    font-size: 12px;
    text-align: center;
  }
</style>
