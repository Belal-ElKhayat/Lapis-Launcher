<script lang="ts">
  import {
    Search,
    Download,
    Users,
    SlidersHorizontal,
    PackagePlus,
    AlertTriangle,
    RefreshCw,
    X,
    Sparkles,
    Loader2,
    Filter,
    Plus,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t, fmt } from '../i18n';
  import {
    errorDetails,
    errorMessage,
    formatCount,
    instanceKindLabel,
    itemIconGradient,
    loaderLabel,
  } from '../format';
  import { toasts } from '../stores/toasts.svelte';
  import { searchModrinth } from '../api/modrinth';
  import { installExtraFile, installMod, installModpack } from '../api/instances';
  import type { Instance, LoaderKind, SearchHit, SearchRequest } from '../api/types';
  import EmptyState from '../components/EmptyState.svelte';
  import Modal from '../components/Modal.svelte';
  import ProjectDrawer from './ProjectDrawer.svelte';

  type ProjectType = 'mod' | 'modpack' | 'resourcepack' | 'shader';
  const PAGE = 20;

  const TYPE_OPTIONS: { id: ProjectType; label: string }[] = [
    { id: 'mod', label: t.discover.typeMod },
    { id: 'modpack', label: t.discover.typeModpack },
    { id: 'resourcepack', label: t.discover.typeResourcepack },
    { id: 'shader', label: t.discover.typeShader },
  ];
  const CATEGORIES: Record<ProjectType, string[]> = {
    mod: ['optimization', 'library', 'management', 'utility', 'technology', 'food', 'decoration', 'worldgen', 'equipment', 'social', 'map', 'information'],
    modpack: ['optimization', 'technology', 'adventure', 'food'],
    resourcepack: ['realistic', 'decoration', 'simplistic'],
    shader: ['shaders', 'realistic'],
  };
  const LOADER_FILTERS: { id: LoaderKind; label: string }[] = [
    { id: 'fabric', label: 'Fabric' },
    { id: 'quilt', label: 'Quilt' },
    { id: 'neoforge', label: 'NeoForge' },
    { id: 'forge', label: 'Forge' },
  ];

  const initialType = (router.route.type as ProjectType) ?? 'mod';
  let projectType = $state<ProjectType>(TYPE_OPTIONS.some((o) => o.id === initialType) ? initialType : 'mod');
  let queryInput = $state('');
  let query = $state('');
  let gameVersion = $state('');
  let loader = $state('');
  let category = $state('');
  let sortIndex = $state('relevance');
  let targetId = $state<string | null>(router.route.instanceId ?? null);
  let drawerProject = $state<string | null>(router.route.project ?? null);

  let results = $state<SearchHit[]>([]);
  let totalHits = $state(0);
  let loading = $state(true);
  let loadingMore = $state(false);
  let error = $state<string | null>(null);
  let busyKey = $state<string | null>(null);
  let picker = $state<{ projectId: string; title: string; projectType: string } | null>(null);
  let pickerOpen = $state(false);
  let sentinel = $state<HTMLDivElement | null>(null);
  let requestSeq = 0;

  const candidateInstances = $derived(
    projectType === 'mod' ? app.instances.filter((i) => i.loader !== 'vanilla') : app.instances
  );
  const targetInstance = $derived<Instance | null>(
    candidateInstances.find((i) => i.id === targetId) ?? candidateInstances[0] ?? null
  );
  const usesLoader = $derived(projectType === 'mod' || projectType === 'modpack');

  const effectiveLoader = $derived(
    loader || (usesLoader && targetInstance && targetInstance.loader !== 'vanilla' ? targetInstance.loader : '')
  );
  const effectiveVersion = $derived(
    gameVersion || (usesLoader && targetInstance ? targetInstance.mcVersion : '')
  );

  const versionOptions = $derived.by(() => {
    const set = new Set<string>(['1.21.4', '1.21.1', '1.20.1']);
    for (const inst of app.instances) set.add(inst.mcVersion);
    return Array.from(set).sort().reverse();
  });

  // Debounce the search box.
  $effect(() => {
    const q = queryInput;
    const id = setTimeout(() => {
      query = q;
    }, 280);
    return () => clearTimeout(id);
  });

  function buildRequest(offset: number): SearchRequest {
    return {
      query: query.trim(),
      projectType,
      gameVersion: effectiveVersion || null,
      loader: usesLoader ? effectiveLoader || null : null,
      category: category || null,
      index: sortIndex,
      offset,
      limit: PAGE,
    };
  }

  async function runSearch() {
    const seq = ++requestSeq;
    loading = true;
    error = null;
    results = [];
    totalHits = 0;
    try {
      const res = await searchModrinth(buildRequest(0));
      if (seq !== requestSeq) return;
      results = res.hits;
      totalHits = res.totalHits;
    } catch (e) {
      if (seq !== requestSeq) return;
      error = errorMessage(e);
    } finally {
      if (seq === requestSeq) loading = false;
    }
  }

  async function loadMore() {
    if (loading || loadingMore || error) return;
    if (results.length >= totalHits) return;
    const seq = requestSeq;
    loadingMore = true;
    try {
      const res = await searchModrinth(buildRequest(results.length));
      if (seq !== requestSeq) return;
      const seen = new Set(results.map((h) => h.projectId));
      results = [...results, ...res.hits.filter((h) => !seen.has(h.projectId))];
      totalHits = res.totalHits;
    } catch (e) {
      if (seq === requestSeq) toasts.error(t.discover.errorTitle, errorMessage(e));
    } finally {
      if (seq === requestSeq) loadingMore = false;
    }
  }

  // Re-run when any filter changes.
  $effect(() => {
    const deps = [query, projectType, effectiveLoader, effectiveVersion, category, sortIndex];
    if (deps.length > 0) void runSearch();
  });

  // Infinite scroll sentinel.
  $effect(() => {
    const el = sentinel;
    if (!el || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) void loadMore();
      },
      { rootMargin: '320px 0px' }
    );
    io.observe(el);
    return () => io.disconnect();
  });

  function setType(type: ProjectType) {
    if (projectType === type) return;
    projectType = type;
    category = '';
    if (type === 'resourcepack' || type === 'shader') {
      loader = '';
      gameVersion = '';
    }
  }

  function clearTarget() {
    targetId = '';
    gameVersion = '';
    loader = '';
  }

  function openDrawer(hit: SearchHit | { projectId: string }) {
    drawerProject = hit.projectId;
  }

  function closeDrawer() {
    drawerProject = null;
  }

  function canInstallOn(inst: Instance, hit: Pick<SearchHit, 'projectType' | 'categories'>): boolean {
    if (hit.projectType === 'resourcepack' || hit.projectType === 'shader' || hit.projectType === 'modpack') return true;
    if (inst.loader === 'vanilla') return false;
    const loaders = hit.categories.filter((c) => ['fabric', 'quilt', 'neoforge', 'forge'].includes(c));
    if (loaders.length > 0 && !loaders.includes(inst.loader)) return false;
    return true;
  }

  async function installTo(
    req: { projectId: string; title: string; projectType: string },
    instanceId: string | null,
    versionId?: string
  ) {
    if (busyKey) return;
    const key = versionId ? `${req.projectId}:${versionId}` : req.projectId;
    busyKey = key;
    try {
      if (req.projectType === 'modpack') {
        const inst = await installModpack(req.projectId, versionId);
        toasts.success(fmt(t.discover.modpackToast, { name: inst.name }));
        pickerOpen = false;
        drawerProject = null;
        router.navigate({ name: 'instance', id: inst.id });
      } else if (!instanceId) {
        picker = { projectId: req.projectId, title: req.title, projectType: req.projectType };
        pickerOpen = true;
      } else if (req.projectType === 'resourcepack' || req.projectType === 'shader') {
        const folder = req.projectType === 'resourcepack' ? 'resourcepacks' : 'shaderpacks';
        await installExtraFile(instanceId, req.projectId, folder, req.title, versionId);
        toasts.success(fmt(t.discover.installedToast, { name: req.title }));
        pickerOpen = false;
      } else {
        const res = await installMod(instanceId, req.projectId, versionId);
        if (res.installed.length > 0) {
          toasts.success(
            res.installed.length === 1
              ? fmt(t.discover.installedToast, { name: req.title })
              : fmt(t.instance.mods.installedMany, { n: res.installed.length })
          );
        } else if (res.alreadyPresent.length > 0) {
          toasts.info(fmt(t.instance.mods.alreadyPresent, { name: req.title }));
        }
        pickerOpen = false;
      }
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      busyKey = null;
      picker = null;
    }
  }

  function installFromCard(hit: SearchHit) {
    const req = { projectId: hit.projectId, title: hit.title, projectType: hit.projectType };
    if (hit.projectType === 'modpack') {
      void installTo(req, null);
      return;
    }
    if (targetInstance) void installTo(req, targetInstance.id);
    else {
      picker = req;
      pickerOpen = true;
    }
  }

  function isBusy(hit: { projectId: string }, versionId?: string): boolean {
    if (!busyKey) return false;
    return busyKey === hit.projectId || (versionId != null && busyKey === `${hit.projectId}:${versionId}`);
  }

  function typeLabelOf(hitType: string): string {
    return TYPE_OPTIONS.find((o) => o.id === hitType)?.label ?? hitType;
  }

  const hasFilters = $derived(!!loader || !!category || !!gameVersion || sortIndex !== 'relevance');
  const pickerTargets = $derived(
    picker
      ? app.instances.filter((inst) =>
          picker!.projectType === 'mod' ? inst.loader !== 'vanilla' : true
        )
      : []
  );
</script>

<div class="screen">
  <div class="screen-inner">
    <header class="screen-header">
      <div>
        <h1>{t.discover.title}</h1>
        <p class="muted disc-sub">{t.discover.subtitle}</p>
      </div>
      {#if candidateInstances.length > 0}
        <label class="target-pick">
          <span class="muted target-label">{t.discover.chooseInstance}</span>
          <select
            class="select"
            value={targetInstance?.id ?? ''}
            onchange={(e) => (targetId = (e.currentTarget as HTMLSelectElement).value)}
            aria-label={t.discover.chooseInstance}
          >
            {#each candidateInstances as inst (inst.id)}
              <option value={inst.id}>{inst.icon ?? '◆'} {inst.name}</option>
            {/each}
          </select>
        </label>
      {/if}
    </header>

    <div class="disc-layout">
      <aside class="filters card" aria-label={t.discover.filters}>
        <div class="filters-head">
          <h3><SlidersHorizontal size={15} /> {t.discover.filters}</h3>
          {#if hasFilters || loader || category || gameVersion}
            <button
              type="button"
              class="btn btn-ghost btn-sm"
              onclick={() => {
                loader = '';
                category = '';
                gameVersion = '';
                sortIndex = 'relevance';
                clearTarget();
              }}
            >
              {t.common.clear}
            </button>
          {/if}
        </div>

        <div class="f-group">
          <span class="f-label">{t.discover.gameVersion}</span>
          <select class="select" bind:value={gameVersion} aria-label={t.discover.gameVersion}>
            <option value="">{t.discover.anyVersion}</option>
            {#each versionOptions as v (v)}
              <option value={v}>{v}</option>
            {/each}
          </select>
        </div>

        {#if usesLoader}
          <div class="f-group">
            <span class="f-label">{t.discover.loader}</span>
            <div class="f-chips">
              <button type="button" class="chip" class:active={loader === ''} aria-pressed={loader === ''} onclick={() => (loader = '')}>
                {t.common.all}
              </button>
              {#each LOADER_FILTERS as lf (lf.id)}
                <button
                  type="button"
                  class="chip"
                  class:active={loader === lf.id}
                  aria-pressed={loader === lf.id}
                  onclick={() => (loader = loader === lf.id ? '' : lf.id)}
                >
                  {lf.label}
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <div class="f-group">
          <span class="f-label">{t.discover.category}</span>
          <div class="f-chips">
            <button type="button" class="chip" class:active={category === ''} aria-pressed={category === ''} onclick={() => (category = '')}>
              {t.discover.anyCategory}
            </button>
            {#each CATEGORIES[projectType] as c (c)}
              <button
                type="button"
                class="chip cap"
                class:active={category === c}
                aria-pressed={category === c}
                onclick={() => (category = category === c ? '' : c)}
              >
                {c}
              </button>
            {/each}
          </div>
        </div>

        <div class="f-group">
          <span class="f-label">{t.discover.sortBy}</span>
          <select class="select" bind:value={sortIndex} aria-label={t.discover.sortBy}>
            <option value="relevance">{t.discover.sortRelevance}</option>
            <option value="downloads">{t.discover.sortDownloads}</option>
            <option value="follows">{t.discover.sortFollows}</option>
            <option value="newest">{t.discover.sortNewest}</option>
            <option value="updated">{t.discover.sortUpdated}</option>
          </select>
        </div>
      </aside>

      <div class="disc-main">
        <div class="disc-top">
          <div class="disc-search">
            <Search size={18} aria-hidden="true" />
            <input
              class="input disc-search-input"
              type="search"
              placeholder={t.discover.searchPlaceholder}
              bind:value={queryInput}
              aria-label={t.discover.searchPlaceholder}
            />
            {#if queryInput}
              <button type="button" class="disc-clear" onclick={() => (queryInput = '')} aria-label={t.common.clear}>
                <X size={15} />
              </button>
            {/if}
          </div>
          <div class="type-tabs no-scrollbar" role="tablist" aria-label={t.discover.projectType}>
            {#each TYPE_OPTIONS as opt (opt.id)}
              <button
                type="button"
                role="tab"
                aria-selected={projectType === opt.id}
                class="type-tab"
                class:active={projectType === opt.id}
                onclick={() => setType(opt.id)}
              >
                {opt.label}
              </button>
            {/each}
          </div>
        </div>

        {#if targetInstance && (effectiveLoader || effectiveVersion)}
          <div class="context-strip">
            <Filter size={13} />
            <span>
              {fmt(t.discover.results, { n: totalHits })} ·
              {targetInstance.icon ?? '◆'} {targetInstance.name}
              {#if effectiveLoader && usesLoader} · {loaderLabel(effectiveLoader)}{/if}
              {#if effectiveVersion && usesLoader} · {effectiveVersion}{/if}
            </span>
            <button type="button" class="context-clear" onclick={clearTarget} title={t.common.clear} aria-label={t.common.clear}>
              <X size={13} />
            </button>
          </div>
        {/if}

        {#if projectType === 'mod' && candidateInstances.length === 0}
          <div class="no-modded">
            <span class="no-modded-icon"><Sparkles size={20} /></span>
            <div class="no-modded-copy">
              <p class="no-modded-title">{t.discover.noInstances}</p>
              <p class="muted">{t.discover.noInstancesText}</p>
            </div>
            <button type="button" class="btn btn-primary btn-sm" onclick={() => router.navigate({ name: 'create' })}>
              <Plus size={15} /> {t.discover.createInstance}
            </button>
          </div>
        {/if}

        {#if loading}
          <div class="disc-grid">
            {#each Array.from({ length: 9 }) as _, i (i)}
              <div class="result-card skeleton-card">
                <div class="rc-head">
                  <div class="skeleton" style="width:46px;height:46px;border-radius:13px"></div>
                  <div class="rc-head-copy">
                    <div class="skeleton" style="height:14px;width:62%"></div>
                    <div class="skeleton" style="height:11px;width:38%;margin-top:7px"></div>
                  </div>
                </div>
                <div class="skeleton" style="height:11px;width:100%;margin-top:12px"></div>
                <div class="skeleton" style="height:11px;width:82%;margin-top:6px"></div>
                <div class="skeleton" style="height:32px;width:100%;margin-top:16px;border-radius:10px"></div>
              </div>
            {/each}
          </div>
        {:else if error}
          <div class="disc-error card">
            <span class="err-icon"><AlertTriangle size={24} /></span>
            <h3>{t.discover.errorTitle}</h3>
            <p class="muted">{t.discover.offlineHint}</p>
            <p class="muted err-detail">{error}</p>
            <button type="button" class="btn btn-secondary" onclick={() => runSearch()}>
              <RefreshCw size={15} /> {t.common.retry}
            </button>
          </div>
        {:else if results.length === 0}
          <EmptyState icon={Search} title={t.discover.noResults} text={t.discover.noResultsText}>
            <button
              type="button"
              class="btn btn-secondary"
              onclick={() => {
                queryInput = '';
                category = '';
                loader = '';
                gameVersion = '';
                clearTarget();
              }}
            >
              {t.library.clearFilters}
            </button>
          </EmptyState>
        {:else}
          <div class="disc-grid">
            {#each results as hit, i (hit.projectId)}
              <article class="result-card stagger-item" style="--i:{i}">
                <button type="button" class="rc-open" onclick={() => openDrawer(hit)} aria-label="{hit.title} — {t.discover.viewProject}"></button>
                <div class="rc-head">
                  {#if hit.iconUrl}
                    <img class="rc-icon" src={hit.iconUrl} alt="" loading="lazy" />
                  {:else}
                    <span class="rc-icon rc-icon-letter" style="background: {itemIconGradient(hit.slug, hit.color)}">
                      {hit.title.charAt(0).toUpperCase()}
                    </span>
                  {/if}
                  <div class="rc-head-copy">
                    <h3 class="rc-title">{hit.title}</h3>
                    <p class="muted rc-author">by {hit.author}</p>
                  </div>
                  <span class="badge rc-type">{typeLabelOf(hit.projectType)}</span>
                </div>
                <p class="rc-desc">{hit.description}</p>
                <div class="rc-meta">
                  <span title="{fmt(t.discover.downloads, { n: hit.downloads })}"><Download size={13} /> {formatCount(hit.downloads)}</span>
                  <span><Users size={13} /> {formatCount(hit.follows)}</span>
                  <div class="rc-cats">
                    {#each hit.categories.slice(0, 2) as c (c)}
                      <span class="mini-cat">{c}</span>
                    {/each}
                  </div>
                </div>
                <div class="rc-actions">
                  <button type="button" class="btn btn-ghost btn-sm rc-details" onclick={() => openDrawer(hit)}>
                    {t.discover.viewProject}
                  </button>
                  {#if hit.projectType === 'modpack' || targetInstance || candidateInstances.length === 0}
                    <button
                      type="button"
                      class="btn btn-primary btn-sm rc-install"
                      onclick={() => installFromCard(hit)}
                      disabled={busyKey !== null || (hit.projectType === 'mod' && candidateInstances.length === 0)}
                      title={hit.projectType === 'mod' && candidateInstances.length === 0 ? t.discover.noInstances : t.discover.install}
                    >
                      {#if isBusy(hit)}
                        <Loader2 size={14} class="spin" /> {t.discover.installing}
                      {:else}
                        <PackagePlus size={14} /> {t.discover.install}
                      {/if}
                    </button>
                  {:else}
                    <button
                      type="button"
                      class="btn btn-primary btn-sm rc-install"
                      onclick={() => installFromCard(hit)}
                      title={t.discover.chooseInstance}
                    >
                      <PackagePlus size={14} /> {t.discover.install}
                    </button>
                  {/if}
                </div>
              </article>
            {/each}
            {#if loadingMore}
              {#each [0, 1, 2] as i (i)}
                <div class="result-card skeleton-card">
                  <div class="rc-head">
                    <div class="skeleton" style="width:46px;height:46px;border-radius:13px"></div>
                    <div class="rc-head-copy">
                      <div class="skeleton" style="height:14px;width:62%"></div>
                      <div class="skeleton" style="height:11px;width:38%;margin-top:7px"></div>
                    </div>
                  </div>
                  <div class="skeleton" style="height:11px;width:100%;margin-top:12px"></div>
                  <div class="skeleton" style="height:11px;width:82%;margin-top:6px"></div>
                </div>
              {/each}
            {/if}
          </div>
          <div bind:this={sentinel} class="sentinel" aria-hidden="true"></div>
          {#if results.length < totalHits}
            <div class="load-more">
              <button type="button" class="btn btn-secondary" onclick={loadMore} disabled={loadingMore}>
                {#if loadingMore}<Loader2 size={15} class="spin" /> {t.discover.loadMore}{:else}{t.common.loading.replace('…', '')} · {totalHits - results.length}{/if}
              </button>
            </div>
          {:else}
            <p class="end-note muted">{t.discover.endOfResults}</p>
          {/if}
        {/if}
      </div>
    </div>
  </div>
</div>

<ProjectDrawer
  projectId={drawerProject}
  {targetInstance}
  compatible={!!targetInstance && (projectType !== 'mod' || targetInstance.loader !== 'vanilla')}
  {busyKey}
  onClose={closeDrawer}
  onInstall={(req) => {
    if (req.projectType === 'modpack') void installTo(req, null, req.versionId);
    else if (targetInstance) void installTo(req, targetInstance.id, req.versionId);
    else {
      picker = req;
      pickerOpen = true;
    }
  }}
/>

<Modal bind:open={pickerOpen} title={t.discover.instancePickerTitle} size="sm">
  {#snippet children()}
    {#if picker}
      <p class="muted picker-for">{picker.title}</p>
      {#if pickerTargets.length === 0}
        <EmptyState icon={Sparkles} title={t.discover.noInstances} text={t.discover.noInstancesText} compact>
          <button type="button" class="btn btn-primary" onclick={() => ((pickerOpen = false), router.navigate({ name: 'create' }))}>
            <Plus size={15} /> {t.discover.createInstance}
          </button>
        </EmptyState>
      {:else}
        <ul class="picker-list">
          {#each pickerTargets as inst (inst.id)}
            {@const compat = canInstallOn(inst, { projectType: picker.projectType, categories: [] })}
            <li>
              <button type="button" class="picker-item" onclick={() => picker && installTo(picker, inst.id)}>
                <span class="picker-glyph">{inst.icon ?? '◆'}</span>
                <span class="picker-copy">
                  <span class="picker-name">{inst.name}</span>
                  <span class="muted picker-meta">
                    {instanceKindLabel(inst)} · {inst.mcVersion}
                    {#if !compat} · {t.discover.instancePickerIncompatible}{/if}
                  </span>
                </span>
                <PackagePlus size={16} />
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  {/snippet}
</Modal>

<style>
  .disc-sub {
    margin-top: 4px;
  }
  .target-pick {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 220px;
  }
  .target-label {
    font-size: 11.5px;
    font-weight: 600;
  }
  .target-pick .select {
    height: 36px;
    font-size: 13px;
  }
  .disc-layout {
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
    gap: 20px;
    align-items: start;
  }
  .filters {
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    position: sticky;
    top: 0;
  }
  .filters-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .filters-head h3 {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 13.5px;
  }
  .filters-head h3 :global(svg) {
    color: var(--accent-2);
  }
  .f-group {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .f-label {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .f-group .select {
    height: 34px;
    font-size: 12.5px;
  }
  .f-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .f-chips .chip {
    height: 26px;
    padding: 0 9px;
    font-size: 11.5px;
  }
  .cap {
    text-transform: capitalize;
  }
  .disc-main {
    min-width: 0;
  }
  .disc-top {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-bottom: 14px;
  }
  .disc-search {
    position: relative;
    flex: 1 1 280px;
    display: flex;
    align-items: center;
  }
  .disc-search > :global(svg) {
    position: absolute;
    left: 13px;
    color: var(--text-muted);
    pointer-events: none;
  }
  .disc-search-input {
    height: 42px;
    padding-left: 40px;
    padding-right: 36px;
    border-radius: var(--radius-md);
    font-size: 14px;
  }
  .disc-search-input::-webkit-search-cancel-button {
    display: none;
  }
  .disc-clear {
    position: absolute;
    right: 10px;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 7px;
    color: var(--text-muted);
  }
  .disc-clear:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .type-tabs {
    display: inline-flex;
    gap: 3px;
    padding: 4px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px solid var(--border);
    overflow-x: auto;
  }
  .type-tab {
    height: 32px;
    padding: 0 13px;
    border-radius: 9px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
    white-space: nowrap;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .type-tab:hover {
    color: var(--text);
  }
  .type-tab.active {
    background: var(--accent-soft);
    color: var(--accent-2);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .context-strip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 5px 8px 5px 11px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-2);
    font-size: 12px;
    font-weight: 500;
    margin-bottom: 14px;
  }
  .context-clear {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    color: inherit;
    opacity: 0.75;
  }
  .context-clear:hover {
    opacity: 1;
    background: color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .no-modded {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 13px 14px;
    margin-bottom: 14px;
    border-radius: var(--radius-md);
    background: linear-gradient(180deg, var(--accent-softer), transparent), var(--surface-1);
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent);
    flex-wrap: wrap;
  }
  .no-modded-icon {
    width: 38px;
    height: 38px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 11px;
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .no-modded-copy {
    flex: 1;
    min-width: 180px;
  }
  .no-modded-title {
    font-weight: 600;
    font-size: 13.5px;
  }
  .no-modded-copy p:last-child {
    font-size: 12px;
    margin-top: 2px;
  }
  .disc-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 14px;
  }
  .result-card {
    position: relative;
    display: flex;
    flex-direction: column;
    padding: 15px 15px 13px;
    border-radius: var(--radius-lg);
    background: linear-gradient(180deg, var(--surface-1), var(--surface-0));
    border: 1px solid var(--border);
    box-shadow: var(--shadow-1);
    transition:
      transform var(--dur-base) var(--ease-spring),
      border-color var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
  }
  .result-card:not(.skeleton-card):hover,
  .result-card:not(.skeleton-card):focus-within {
    transform: translate3d(0, -3px, 0);
    border-color: var(--border-strong);
    box-shadow: var(--shadow-2);
  }
  .rc-open {
    position: absolute;
    inset: 0;
    z-index: 1;
    border-radius: inherit;
  }
  .rc-open:focus-visible {
    outline: 2px solid var(--accent-2);
    outline-offset: 2px;
  }
  .rc-head {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
  }
  .rc-icon {
    width: 46px;
    height: 46px;
    flex: none;
    border-radius: 13px;
    object-fit: cover;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.14);
  }
  .rc-icon-letter {
    display: grid;
    place-items: center;
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 21px;
    color: #fff;
  }
  .rc-head-copy {
    flex: 1;
    min-width: 0;
  }
  .rc-title {
    font-size: 15px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rc-author {
    font-size: 12px;
    margin-top: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .rc-type {
    flex: none;
    align-self: flex-start;
  }
  .rc-desc {
    margin-top: 11px;
    font-size: 12.8px;
    line-height: 1.5;
    color: var(--text-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    min-height: 39px;
  }
  .rc-meta {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 11px;
    font-size: 12px;
    color: var(--text-2);
  }
  .rc-meta > span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
  }
  .rc-meta :global(svg) {
    color: var(--accent-2);
  }
  .rc-cats {
    margin-left: auto;
    display: flex;
    gap: 4px;
    overflow: hidden;
  }
  .mini-cat {
    font-size: 10.5px;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    color: var(--text-muted);
    text-transform: capitalize;
    white-space: nowrap;
  }
  .rc-actions {
    position: relative;
    z-index: 2;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-top: 13px;
    padding-top: 11px;
    border-top: 1px solid var(--border);
  }
  .rc-details {
    padding: 0 6px;
  }
  .rc-install {
    min-width: 94px;
  }
  .sentinel {
    height: 1px;
  }
  .load-more {
    display: flex;
    justify-content: center;
    margin-top: 18px;
  }
  .end-note {
    text-align: center;
    font-size: 12px;
    margin-top: 20px;
  }
  .disc-error {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 9px;
    text-align: center;
    padding: 48px 24px;
  }
  .err-icon {
    width: 52px;
    height: 52px;
    display: grid;
    place-items: center;
    border-radius: 15px;
    background: var(--warning-soft);
    color: var(--warning);
  }
  .err-detail {
    font-size: 11.5px;
    max-width: 420px;
    overflow-wrap: anywhere;
  }
  .picker-for {
    font-size: 12.5px;
    margin-bottom: 10px;
  }
  .picker-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .picker-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 11px;
    text-align: left;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
    color: var(--accent-2);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-spring);
  }
  .picker-item:hover {
    border-color: var(--accent);
    transform: translate3d(0, -1px, 0);
  }
  .picker-glyph {
    width: 36px;
    height: 36px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 11px;
    font-size: 18px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .picker-copy {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .picker-name {
    font-weight: 600;
    font-size: 13.5px;
    color: var(--text);
  }
  .picker-meta {
    font-size: 11.5px;
    margin-top: 2px;
  }
  @media (max-width: 1000px) {
    .disc-layout {
      grid-template-columns: 1fr;
    }
    .filters {
      position: static;
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .filters-head {
      grid-column: 1 / -1;
    }
  }
  @media (max-width: 640px) {
    .filters {
      grid-template-columns: 1fr;
    }
  }
</style>
