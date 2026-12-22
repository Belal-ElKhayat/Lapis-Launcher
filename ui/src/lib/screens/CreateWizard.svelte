<script lang="ts">
  import {
    ArrowLeft,
    ArrowRight,
    Check,
    Search,
    Layers,
    Plus,
    Loader2,
    AlertCircle,
    Sparkles,
    Cpu,
    RefreshCw,
    ExternalLink,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t, fmt } from '../i18n';
  import {
    ACCENT_SWATCHES,
    errorDetails,
    errorMessage,
    formatDate,
    loaderLabel,
  } from '../format';
  import { toasts } from '../stores/toasts.svelte';
  import Gem from '../components/Gem.svelte';
  import { listLoaderVersions, listVersions } from '../api/system';
  import { createInstance, openExternal } from '../api/instances';
  import type { EditionInfo, LoaderKind, LoaderVersionInfo, VersionSummary } from '../api/types';

  const ICONS = ['🌿', '⚗️', '⚙️', '🧪', '⚡', '📼', '🧊', '📦', '🏕️', '🌌', '🗺️', '🔥', '💎', '🐉', '🛠️', '🎯'];
  const LOADER_OPTIONS: { id: LoaderKind; glyph: string; title: string; text: string }[] = [
    { id: 'vanilla', glyph: '◆', title: t.loader.vanilla, text: t.wizard.loaderVanilla },
    { id: 'fabric', glyph: '🧵', title: t.loader.fabric, text: t.wizard.loaderFabric },
    { id: 'quilt', glyph: '🧶', title: t.loader.quilt, text: t.wizard.loaderQuilt },
    { id: 'neoforge', glyph: '⚒️', title: t.loader.neoforge, text: t.wizard.loaderNeoForge },
    { id: 'forge', glyph: '🔨', title: t.loader.forge, text: t.wizard.loaderForge },
  ];

  let step = $state(0);
  let versions = $state<VersionSummary[]>([]);
  let versionsLoading = $state(true);
  let versionsError = $state<string | null>(null);
  let versionFilter = $state<'release' | 'snapshot' | 'all'>('release');
  let versionSearch = $state('');
  let selectedVersion = $state<string | null>(null);

  const EDITION_GLYPHS: Record<string, string> = { java: '◆', horizon: '⚡', bedrock: '🧱' };
  const FALLBACK_EDITIONS: EditionInfo[] = [
    {
      id: 'java',
      displayName: 'Minecraft: Java Edition',
      experimental: false,
      available: true,
      implemented: true,
      state: 'ready',
      detail: null,
      version: null,
      mcVersion: null,
      gamePath: null,
      resourcesPath: null,
      gameHome: null,
    },
    {
      id: 'horizon',
      displayName: 'Horizon',
      experimental: true,
      available: false,
      implemented: true,
      state: 'not-installed',
      detail: null,
      version: null,
      mcVersion: null,
      gamePath: null,
      resourcesPath: null,
      gameHome: null,
    },
    {
      id: 'bedrock',
      displayName: 'Minecraft: Bedrock Edition',
      experimental: true,
      available: false,
      implemented: false,
      state: 'coming-soon',
      detail: null,
      version: null,
      mcVersion: null,
      gamePath: null,
      resourcesPath: null,
      gameHome: null,
    },
  ];
  let edition = $state('java');
  const editionOptions = $derived(app.editions.length > 0 ? app.editions : FALLBACK_EDITIONS);

  function editionName(ed: EditionInfo): string {
    if (ed.id === 'java') return t.editions.java;
    if (ed.id === 'horizon') return t.editions.horizon;
    if (ed.id === 'bedrock') return t.editions.bedrock;
    return ed.displayName;
  }
  function editionText(ed: EditionInfo): string {
    if (ed.id === 'java') return t.editions.javaText;
    if (ed.id === 'horizon') return t.editions.horizonText;
    if (ed.id === 'bedrock') return t.editions.bedrockText;
    return ed.detail ?? '';
  }
  function editionGlyph(ed: EditionInfo): string {
    return EDITION_GLYPHS[ed.id] ?? '◆';
  }
  const selectedEditionInfo = $derived(editionOptions.find((e) => e.id === edition) ?? null);
  const isJava = $derived(edition === 'java');
  const isBedrock = $derived(edition === 'bedrock');
  const horizonReady = $derived(edition === 'horizon' && selectedEditionInfo?.state === 'ready');
  const bedrockReady = $derived(edition === 'bedrock' && selectedEditionInfo?.state === 'ready');
  const horizonComingSoon = $derived(
    edition === 'horizon' &&
      (!selectedEditionInfo || !selectedEditionInfo.implemented || selectedEditionInfo.state === 'coming-soon')
  );

  function selectEdition(id: string) {
    if (edition === id) return;
    edition = id;
    step = 0;
    nameTouched = false;
  }

  // Virtualized version list
  const ROW = 48;
  let listEl = $state<HTMLDivElement | null>(null);
  let listScroll = $state(0);
  let listHeight = $state(380);

  let loader = $state<LoaderKind>('vanilla');
  let loaderVer = $state<string | null>(null);
  let loaderVersions = $state<LoaderVersionInfo[]>([]);
  let loaderLoading = $state(false);
  let loaderError = $state<string | null>(null);

  let name = $state('');
  let nameTouched = $state(false);
  let icon = $state<string | null>('🌿');
  let accent = $state<string | null>(null);
  let group = $state('');
  let memoryMb = $state(4096);
  let preset = $state('balanced');
  let creating = $state(false);
  let rechecking = $state(false);

  const groups = $derived(
    Array.from(new Set(app.instances.map((i) => i.group).filter((g): g is string => !!g))).sort()
  );

  $effect(() => {
    memoryMb = app.settings.defaultMemoryMb;
    preset = app.settings.jvmPreset;
  });

  async function loadVersions() {
    versionsLoading = true;
    versionsError = null;
    try {
      versions = await listVersions(true, false);
    } catch (e) {
      versionsError = errorMessage(e);
    } finally {
      versionsLoading = false;
    }
  }

  $effect(() => {
    void loadVersions();
  });

  const latestRelease = $derived(versions.find((v) => v.type === 'release')?.id ?? null);
  const latestSnapshot = $derived(versions.find((v) => v.type === 'snapshot')?.id ?? null);

  const filteredVersions = $derived.by(() => {
    const q = versionSearch.trim().toLowerCase();
    return versions.filter((v) => {
      if (versionFilter === 'release' && v.type !== 'release') return false;
      if (versionFilter === 'snapshot' && v.type !== 'snapshot') return false;
      if (q && !v.id.toLowerCase().includes(q)) return false;
      return true;
    });
  });

  const vStart = $derived(Math.max(0, Math.floor(listScroll / ROW) - 4));
  const vVisible = $derived(Math.ceil(listHeight / ROW) + 12);
  const vSlice = $derived(filteredVersions.slice(vStart, vStart + vVisible));

  $effect(() => {
    if (!listEl) return;
    const ro = new ResizeObserver(() => {
      if (listEl) listHeight = listEl.clientHeight;
    });
    ro.observe(listEl);
    listHeight = listEl.clientHeight;
    return () => ro.disconnect();
  });

  // Select the latest release once versions arrive.
  $effect(() => {
    if (!selectedVersion && latestRelease) selectedVersion = latestRelease;
  });

  // Load loader versions when the loader or version changes.
  $effect(() => {
    const l = loader;
    const v = selectedVersion;
    if (l === 'vanilla' || !v) {
      loaderVersions = [];
      loaderVer = null;
      loaderError = null;
      loaderLoading = false;
      return;
    }
    loaderLoading = true;
    loaderError = null;
    loaderVersions = [];
    loaderVer = null;
    void listLoaderVersions(l, v)
      .then((list) => {
        loaderVersions = list;
        if (list.length > 0) loaderVer = list[0].version;
      })
      .catch((e) => {
        loaderError = errorMessage(e);
      })
      .finally(() => {
        loaderLoading = false;
      });
  });

  const defaultName = $derived(
    edition === 'horizon'
      ? fmt(t.wizard.nameDefaultHorizon, { version: selectedEditionInfo?.version ?? '' }).trim()
      : edition === 'bedrock'
        ? fmt(t.wizard.nameDefaultBedrock, { version: selectedEditionInfo?.version ?? '' }).trim()
        : fmt(t.wizard.nameDefault, {
            loader: loader === 'vanilla' ? 'Minecraft' : loaderLabel(loader),
            version: selectedVersion ?? '',
          })
  );

  $effect(() => {
    if (!nameTouched) name = defaultName;
  });

  const versionMeta = $derived(versions.find((v) => v.id === selectedVersion) ?? null);

  function estimateJava(version: string | null): number {
    if (!version) return 21;
    const m = /^1\.(\d+)(?:\.(\d+))?/.exec(version);
    if (!m) return 21;
    const minor = Number(m[1]);
    const patch = Number(m[2] ?? 0);
    if (minor >= 20 && patch >= 5) return 21;
    if (minor >= 18) return 17;
    if (minor === 17) return 16;
    return 8;
  }

  function estimateSize(version: string | null, load: LoaderKind): string {
    if (!version) return t.wizard.estMedium;
    let base = t.wizard.estMedium;
    if (version.startsWith('1.8') || version.startsWith('1.7') || version.startsWith('1.12')) base = t.wizard.estSmall;
    else if (version.startsWith('1.2') || version.startsWith('1.19') || version.startsWith('1.20')) base = t.wizard.estMedium;
    if (version.includes('snapshot') || /^\d+w\d+[a-z]$/.test(version)) base = t.wizard.estLarge;
    return load === 'vanilla' ? base : `${base} +`;
  }

  const javaMajor = $derived(estimateJava(selectedVersion));
  const loaderReady = $derived(loader === 'vanilla' || (!loaderLoading && !loaderError && loaderVer !== null));
  const steps = $derived(
    isJava
      ? [t.wizard.steps.version, t.wizard.steps.loader, t.wizard.steps.details]
      : horizonReady || bedrockReady
        ? [t.wizard.steps.details]
        : []
  );
  const canNext = $derived.by(() => {
    if (!isJava) return true;
    if (step === 0) return !!selectedVersion;
    if (step === 1) return loaderReady;
    return true;
  });

  function next() {
    if (steps.length === 0 || !canNext) return;
    if (step < steps.length - 1) step += 1;
    else if (isJava || horizonReady || bedrockReady) void create();
  }

  function back() {
    if (step > 0) step -= 1;
    else router.navigate({ name: 'library' });
  }

  async function create() {
    if (creating) return;
    const mcVersion = isJava
      ? selectedVersion
      : (selectedEditionInfo?.mcVersion ?? selectedEditionInfo?.version ?? 'Bedrock');
    if (!mcVersion) return;
    if (isJava && !loaderReady) return;
    if (!isJava && !horizonReady && !bedrockReady) return;
    creating = true;
    try {
      const inst = await createInstance({
        edition,
        name: name.trim() || defaultName,
        mcVersion,
        loader: isJava ? loader : 'vanilla',
        loaderVersion: isJava && loader !== 'vanilla' ? loaderVer : null,
        icon,
        accent,
        memoryMb: isJava ? memoryMb : null,
        jvmPreset: isJava ? preset : null,
        group: group.trim() || null,
      });
      toasts.success(fmt(t.toasts.instanceCreated, { name: inst.name }));
      router.navigate({ name: 'instance', id: inst.id });
      if (isJava) await app.install(inst.id);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      creating = false;
    }
  }

  function selectVersion(id: string) {
    selectedVersion = id;
    if (loaderVer) loaderVer = null;
  }

  async function openHorizonSite() {
    try {
      await openExternal('https://playhorizon.dev');
    } catch (e) {
      toasts.error(t.editions.setupOpenFailed, errorMessage(e), errorDetails(e));
    }
  }

  async function recheckHorizon() {
    if (rechecking) return;
    rechecking = true;
    try {
      await app.refreshEditions();
      const info = app.editions.find((e) => e.id === 'horizon');
      if (info?.state === 'ready') {
        toasts.success(t.editions.setupRecheckReady, info.detail ?? undefined);
      } else {
        toasts.info(t.editions.setupRecheckNotYet, t.editions.setupRecheckNotYetDetail);
      }
    } catch (e) {
      toasts.error(t.editions.setupRecheckFailed, errorMessage(e), errorDetails(e));
    } finally {
      rechecking = false;
    }
  }

  async function openBedrockStore() {
    try {
      await openExternal('https://apps.microsoft.com/detail/9NBLGGH2JHXJ');
    } catch (e) {
      toasts.error(t.editions.bedrockStoreFailed, errorMessage(e), errorDetails(e));
    }
  }

  async function recheckBedrock() {
    if (rechecking) return;
    rechecking = true;
    try {
      await app.refreshEditions();
      const info = app.editions.find((e) => e.id === 'bedrock');
      if (info?.state === 'ready') {
        toasts.success(t.editions.bedrockRecheckReady, info.detail ?? undefined);
      } else {
        toasts.info(t.editions.bedrockRecheckNotYet, t.editions.bedrockRecheckNotYetDetail);
      }
    } catch (e) {
      toasts.error(t.editions.bedrockRecheckFailed, errorMessage(e), errorDetails(e));
    } finally {
      rechecking = false;
    }
  }
</script>

<div class="screen">
  <div class="screen-inner wizard">
    <header class="wiz-head">
      <button type="button" class="btn btn-ghost" onclick={back}>
        <ArrowLeft size={16} /> {step === 0 ? t.instance.back : t.common.back}
      </button>
      <div class="wiz-title">
        <h1>{t.wizard.title}</h1>
        {#if steps.length > 0}
          <p class="muted">{fmt(t.wizard.stepOf, { n: step + 1, m: steps.length })}</p>
        {:else}
          <p class="muted">{t.editions.title}</p>
        {/if}
      </div>
    </header>

    <div class="edition-strip">
      <span class="edition-strip-label">{t.editions.title}</span>
      <div class="edition-grid" role="radiogroup" aria-label={t.editions.title}>
        {#each editionOptions as ed (ed.id)}
          <button
            type="button"
            role="radio"
            aria-checked={edition === ed.id}
            class="edition-card {edition === ed.id ? 'selected' : ''} {ed.state === 'ready' ? '' : 'soon'}"
            onclick={() => selectEdition(ed.id)}
          >
            <span class="edition-glyph" aria-hidden="true">{editionGlyph(ed)}</span>
            <span class="edition-name">{editionName(ed)}</span>
            {#if ed.experimental}<span class="badge">{t.editions.experimental}</span>{/if}
            {#if ed.state === 'ready' && ed.implemented}
              <span class="badge badge-success">{t.editions.ready}</span>
            {:else if ed.state === 'coming-soon' || !ed.implemented}
              <span class="badge badge-gold">{t.editions.comingSoon}</span>
            {:else}
              <span class="badge badge-gold">{t.editions.needsSetup}</span>
            {/if}
          </button>
        {/each}
      </div>
    </div>

    {#if steps.length > 0}
      <ol class="stepper" aria-label={t.wizard.title}>
        {#each steps as label, i}
          <li class:active={i === step} class:done={i < step}>
            <button type="button" class="step-btn" onclick={() => {
                if (i < step) step = i;
              }} disabled={i > step}>
              <span class="step-dot">{#if i < step}<Check size={13} />{:else}{i + 1}{/if}</span>
              <span class="step-label">{label}</span>
            </button>
            {#if i < steps.length - 1}<span class="step-line" class:filled={i < step}></span>{/if}
          </li>
        {/each}
      </ol>
    {/if}

    {#if isJava && step === 0}
      <div class="step-pane fade-in">
        <div class="pane-head">
          <h2>{t.wizard.versionTitle}</h2>
          <p class="muted">{t.wizard.versionText}</p>
        </div>
        <div class="version-layout">
          <div class="card version-picker">
            <div class="picker-tools">
              <div class="picker-search">
                <Search size={15} aria-hidden="true" />
                <input
                  class="input"
                  type="search"
                  placeholder={t.wizard.searchVersions}
                  bind:value={versionSearch}
                  aria-label={t.wizard.searchVersions}
                />
              </div>
              <div class="filter-chips" role="group" aria-label={t.wizard.filterReleases}>
                <button type="button" class="chip" class:active={versionFilter === 'release'} aria-pressed={versionFilter === 'release'} onclick={() => (versionFilter = 'release')}>
                  {t.wizard.filterReleases}
                </button>
                <button type="button" class="chip" class:active={versionFilter === 'snapshot'} aria-pressed={versionFilter === 'snapshot'} onclick={() => (versionFilter = 'snapshot')}>
                  {t.wizard.filterSnapshots}
                </button>
                <button type="button" class="chip" class:active={versionFilter === 'all'} aria-pressed={versionFilter === 'all'} onclick={() => (versionFilter = 'all')}>
                  {t.common.all}
                </button>
              </div>
            </div>
            {#if versionFilter === 'snapshot'}
              <p class="snapshot-note"><AlertCircle size={13} /> {t.wizard.filterSnapshotsNote}</p>
            {/if}
            {#if versionsLoading}
              <div class="v-skeletons">
                {#each [0, 1, 2, 3, 4, 5] as i (i)}
                  <div class="skeleton" style="height:{ROW - 8}px"></div>
                {/each}
              </div>
            {:else if versionsError}
              <div class="v-error">
                <AlertCircle size={18} />
                <p>{t.errors.network}</p>
                <p class="muted small">{versionsError}</p>
                <button type="button" class="btn btn-secondary btn-sm" onclick={loadVersions}>{t.common.retry}</button>
              </div>
            {:else if filteredVersions.length === 0}
              <p class="v-empty muted">{t.wizard.noVersions}</p>
            {:else}
              <div
                class="v-list"
                bind:this={listEl}
                onscroll={(e) => (listScroll = (e.currentTarget as HTMLDivElement).scrollTop)}
                role="listbox"
                aria-label={t.wizard.versionTitle}
                tabindex="0"
              >
                <div class="v-inner" style="height: {filteredVersions.length * ROW}px">
                  <div class="v-slice" style="transform: translateY({vStart * ROW}px)">
                    {#each vSlice as v (v.id)}
                      <button
                        type="button"
                        role="option"
                        aria-selected={selectedVersion === v.id}
                        class="v-row"
                        class:selected={selectedVersion === v.id}
                        style="height:{ROW - 4}px"
                        onclick={() => selectVersion(v.id)}
                      >
                        <span class="radio-dot" aria-hidden="true"></span>
                        <span class="v-name">{v.id}</span>
                        {#if v.id === latestRelease}<span class="badge badge-accent">{t.wizard.latestRelease}</span>{/if}
                        {#if v.id === latestSnapshot}<span class="badge badge-gold">{t.wizard.latestSnapshot}</span>{/if}
                        <span class="badge v-type" class:snap={v.type === 'snapshot'} class:old={v.type !== 'release' && v.type !== 'snapshot'}>
                          {v.type === 'release' ? t.wizard.filterReleases.replace(/s$/, '') : v.type === 'snapshot' ? t.wizard.filterSnapshots.replace(/s$/, '') : v.type}
                        </span>
                        <span class="v-date muted">{formatDate(v.releaseTime ?? v.time)}</span>
                      </button>
                    {/each}
                  </div>
                </div>
              </div>
            {/if}
          </div>

          <aside class="card side-card">
            {#if selectedVersion}
              <div class="side-art">
                <Gem size={56} shimmer />
              </div>
              <p class="eyebrow">{t.wizard.steps.version}</p>
              <h2 class="side-version">{selectedVersion}</h2>
              {#if versionMeta}
                <p class="muted side-date">{formatDate(versionMeta.releaseTime ?? versionMeta.time)}</p>
              {/if}
              <dl class="side-facts">
                <div>
                  <dt><Cpu size={14} /> Java</dt>
                  <dd>Java {javaMajor}</dd>
                </div>
                <div>
                  <dt><Layers size={14} /> {t.instance.overview.loader}</dt>
                  <dd>{loader === 'vanilla' ? t.loader.vanilla : loaderLabel(loader)}</dd>
                </div>
              </dl>
              <p class="muted side-hint">{t.wizard.summaryJava.replace('{major}', String(javaMajor))}</p>
            {:else}
              <p class="muted">{t.wizard.noVersions}</p>
            {/if}
          </aside>
        </div>
      </div>
    {:else if isJava && step === 1}
      <div class="step-pane fade-in">
        <div class="pane-head">
          <h2>{t.wizard.loadersTitle}</h2>
          <p class="muted">{t.wizard.loadersText}</p>
        </div>
        <div class="loader-grid">
          {#each LOADER_OPTIONS as opt, i (opt.id)}
            <button
              type="button"
              class="loader-card stagger-item"
              class:selected={loader === opt.id}
              style="--i:{i}"
              aria-pressed={loader === opt.id}
              onclick={() => (loader = opt.id)}
            >
              <span class="loader-glyph">{opt.glyph}</span>
              <span class="loader-name">{opt.title}</span>
              <span class="muted loader-text">{opt.text}</span>
              <span class="loader-check" aria-hidden="true"><Check size={13} /></span>
            </button>
          {/each}
        </div>

        <div class="card loader-detail">
          {#if loader === 'vanilla'}
            <div class="ld-row">
              <span class="ld-icon"><Sparkles size={17} /></span>
              <div>
                <p class="ld-title">Minecraft {selectedVersion}</p>
                <p class="muted ld-text">{t.wizard.loaderVanilla}</p>
              </div>
            </div>
          {:else if loaderLoading}
            <div class="ld-row">
              <Loader2 size={17} class="spin" />
              <p class="muted">{t.wizard.loaderVersionLoading}</p>
            </div>
          {:else if loaderError}
            <div class="ld-error">
              <AlertCircle size={17} />
              <div>
                <p class="ld-title">{t.wizard.loaderNotSupported}</p>
                <p class="muted ld-text">{loaderError}</p>
              </div>
            </div>
          {:else if loaderVersions.length === 0}
            <div class="ld-row">
              <AlertCircle size={17} />
              <p class="muted">{t.wizard.loaderVersionNone}</p>
            </div>
          {:else}
            <div class="ld-select-row">
              <label class="ld-label" for="wiz-loader-ver">{loaderLabel(loader)} — {t.wizard.loaderVersion}</label>
              <div class="ld-select-box">
                <select id="wiz-loader-ver" class="select" bind:value={loaderVer}>
                  {#each loaderVersions as lv (lv.version)}
                    <option value={lv.version}>{lv.version}{lv.stable ? ` · ${t.wizard.loaderVersionStable}` : ''}</option>
                  {/each}
                </select>
                {#if loaderVer === loaderVersions[0]?.version}
                  <span class="badge badge-accent">{t.wizard.loaderVersionLatest}</span>
                {/if}
              </div>
              <p class="muted ld-text">
                {loaderLabel(loader)} {loaderVer} · Minecraft {selectedVersion}
              </p>
            </div>
          {/if}
        </div>
      </div>
    {:else if (isJava && step === 2) || horizonReady || bedrockReady}
      <div class="step-pane fade-in">
        <div class="pane-head">
          <h2>{t.wizard.detailsTitle}</h2>
          <p class="muted">
            {isJava
              ? t.wizard.detailsText
              : horizonReady
                ? t.wizard.horizonDetailsText
                : t.wizard.bedrockDetailsText}
          </p>
        </div>
        <div class="details-layout">
          <div class="card form-card">
            {#if horizonReady && selectedEditionInfo}
              <div class="horizon-box">
                <p class="hbox-title">
                  <Sparkles size={15} />
                  {fmt(t.editions.horizonDetected, {
                    version: selectedEditionInfo.version ?? '',
                    mcVersion: selectedEditionInfo.mcVersion ?? '',
                  })}
                </p>
                {#if selectedEditionInfo.gamePath}
                  <p class="muted hbox-path">
                    <span>{t.wizard.horizonInstall}</span>
                    <code>{selectedEditionInfo.gamePath}</code>
                  </p>
                {/if}
                {#if selectedEditionInfo.resourcesPath}
                  <p class="muted hbox-path">
                    <span>{t.wizard.horizonResources}</span>
                    <code>{selectedEditionInfo.resourcesPath}</code>
                  </p>
                {/if}
                <p class="muted hbox-note">{t.editions.horizonDirect}</p>
              </div>
            {:else if bedrockReady && selectedEditionInfo}
              <div class="horizon-box">
                <p class="hbox-title">
                  <Sparkles size={15} />
                  {selectedEditionInfo.version
                    ? fmt(t.editions.bedrockDetected, { version: selectedEditionInfo.version })
                    : t.editions.bedrockDetectedNoVersion}
                </p>
                <p class="muted hbox-note">{t.editions.bedrockDirect}</p>
                <p class="muted hbox-note">{t.editions.bedrockOwnershipNote}</p>
              </div>
            {/if}
            <label class="field">
              <span class="field-label">{t.wizard.name}</span>
              <input
                class="input"
                type="text"
                maxlength="64"
                placeholder={t.wizard.namePlaceholder}
                bind:value={name}
                oninput={() => (nameTouched = true)}
              />
            </label>
            <div class="field">
              <span class="field-label">{t.wizard.icon}</span>
              <div class="icon-grid">
                {#each ICONS as ic (ic)}
                  <button
                    type="button"
                    class="icon-option"
                    class:selected={icon === ic}
                    aria-pressed={icon === ic}
                    aria-label={ic}
                    onclick={() => (icon = ic)}
                  >{ic}</button>
                {/each}
              </div>
            </div>
            <div class="field">
              <span class="field-label">{t.wizard.accent}</span>
              <div class="swatches">
                {#each ACCENT_SWATCHES as color}
                  <button
                    type="button"
                    class="swatch"
                    class:selected={accent === color}
                    style="background: {color}"
                    onclick={() => (accent = color)}
                    aria-label={color}
                    aria-pressed={accent === color}
                    title={color}
                  ></button>
                {/each}
              </div>
              <p class="muted field-hint">{t.wizard.accentText}</p>
            </div>
            <div class="two-col">
              <label class="field">
                <span class="field-label">{t.wizard.group}</span>
                <input class="input" type="text" list="wiz-groups" placeholder={t.wizard.groupPlaceholder} bind:value={group} />
                <datalist id="wiz-groups">
                  {#each groups as g}<option value={g}></option>{/each}
                </datalist>
              </label>
              {#if isJava}
                <label class="field">
                  <span class="field-label">{t.wizard.preset}</span>
                  <select class="select" bind:value={preset}>
                    {#each app.jvmPresets as p (p)}
                      <option value={p}>{p}</option>
                    {/each}
                  </select>
                </label>
              {/if}
            </div>
            {#if isJava}
              <div class="field">
                <div class="label-row">
                  <span class="field-label">{t.wizard.memory}</span>
                  <span class="mem-readout">{memoryMb} MB · ≈ {(memoryMb / 1024).toFixed(1)} GB</span>
                </div>
                <input
                  class="range"
                  type="range"
                  min="1024"
                  max="16384"
                  step="256"
                  bind:value={memoryMb}
                  style="--fill:{((memoryMb - 1024) / (16384 - 1024)) * 100}%"
                  aria-label={t.wizard.memory}
                />
              </div>
            {/if}
          </div>

          <aside class="card summary-card">
            <p class="eyebrow">{t.wizard.summary}</p>
            <div
              class="sum-banner"
              style="background: linear-gradient(135deg, {accent ?? '#3d6bff'} 0%, var(--surface-3) 130%)"
            >
              <span class="sum-glyph">{icon ?? '◆'}</span>
            </div>
            <h3 class="sum-name">{name.trim() || defaultName}</h3>
            <ul class="sum-list">
              {#if isJava}
                <li><span class="muted">{t.instance.overview.version}</span><span>Minecraft {selectedVersion}</span></li>
                <li>
                  <span class="muted">{t.instance.overview.loader}</span>
                  <span>{loader === 'vanilla' ? t.loader.vanilla : `${loaderLabel(loader)} ${loaderVer ?? ''}`}</span>
                </li>
                <li><span class="muted">{t.instance.overview.memory}</span><span>{memoryMb} MB</span></li>
                <li><span class="muted">{t.instance.overview.java}</span><span>Java {javaMajor}</span></li>
                <li>
                  <span class="muted">{t.wizard.summary}</span>
                  <span>{fmt(t.wizard.summarySize, { size: estimateSize(selectedVersion, loader) })}</span>
                </li>
              {:else if horizonReady}
                <li><span class="muted">{t.wizard.summaryEdition}</span><span>{t.editions.horizon}</span></li>
                <li><span class="muted">{t.instance.overview.version}</span><span>Minecraft {selectedEditionInfo?.mcVersion}</span></li>
                <li><span class="muted">{t.wizard.horizonInstall}</span><span>{selectedEditionInfo?.version}</span></li>
                <li><span class="muted">{t.wizard.summary}</span><span>{t.wizard.summaryHorizonSize}</span></li>
              {:else}
                <li><span class="muted">{t.wizard.summaryEdition}</span><span>{t.editions.bedrock}</span></li>
                <li><span class="muted">{t.instance.overview.version}</span><span>{selectedEditionInfo?.version ?? 'Microsoft Store'}</span></li>
                <li><span class="muted">{t.wizard.summary}</span><span>{t.wizard.summaryBedrockSize}</span></li>
              {/if}
            </ul>
            <p class="muted sum-note">
              {isJava
                ? t.wizard.summaryInstall
                : horizonReady
                  ? t.wizard.summaryHorizonInstall
                  : t.wizard.summaryBedrockInstall}
            </p>
          </aside>
        </div>
      </div>
    {:else if horizonComingSoon}
      <div class="step-pane fade-in">
        <div class="pane-head">
          <h2>
            {fmt(t.editions.comingSoonTitle, {
              name: selectedEditionInfo ? editionName(selectedEditionInfo) : t.editions.horizon,
            })}
          </h2>
          <p class="muted">
            {selectedEditionInfo?.detail ?? (selectedEditionInfo ? editionText(selectedEditionInfo) : '')}
          </p>
        </div>
        <div class="card edition-soon">
          <div class="soon-glyph" aria-hidden="true">
            {selectedEditionInfo ? editionGlyph(selectedEditionInfo) : '⚡'}
          </div>
          <p class="muted soon-text">{t.editions.comingSoonText}</p>
          <button type="button" class="btn btn-secondary" onclick={() => selectEdition('java')}>
            {t.editions.backToJava}
          </button>
        </div>
      </div>
    {:else if isBedrock}
      <div class="step-pane fade-in">
        <div class="pane-head">
          <h2>{t.editions.bedrockSetupTitle}</h2>
          <p class="muted">{selectedEditionInfo?.detail ?? t.editions.bedrockSetupIntro}</p>
        </div>
        <div class="card edition-soon">
          <div class="soon-glyph" aria-hidden="true">{editionGlyph(selectedEditionInfo ?? FALLBACK_EDITIONS[2])}</div>
          <p class="soon-text">{t.editions.bedrockSetupIntro}</p>
          <div class="setup-actions">
            {#if selectedEditionInfo?.implemented}
              <button type="button" class="btn btn-secondary" onclick={openBedrockStore}>
                <ExternalLink size={16} /> {t.editions.bedrockOpenStore}
              </button>
              <button type="button" class="btn btn-primary" onclick={recheckBedrock} disabled={rechecking}>
                <RefreshCw size={16} class={rechecking ? 'spin' : ''} />
                {rechecking ? t.editions.setupRechecking : t.editions.setupRecheck}
              </button>
            {/if}
            <button type="button" class="btn btn-secondary" onclick={() => selectEdition('java')}>
              {t.editions.backToJava}
            </button>
          </div>
          <p class="muted setup-note">{t.editions.bedrockSetupNote}</p>
          <p class="muted setup-note">{t.editions.bedrockOwnershipNote}</p>
        </div>
      </div>
    {:else}
      <div class="step-pane fade-in">
        <div class="pane-head">
          <h2>{t.editions.setupTitle}</h2>
          <p class="muted">{selectedEditionInfo?.detail ?? t.editions.setupIntro}</p>
        </div>
        <div class="card edition-soon">
          <div class="soon-glyph" aria-hidden="true">{editionGlyph(selectedEditionInfo ?? FALLBACK_EDITIONS[1])}</div>
          <p class="soon-text">{t.editions.setupIntro}</p>
          <ol class="setup-steps">
            <li>{t.editions.setupStep1}</li>
            <li>{t.editions.setupStep2}</li>
            <li>{t.editions.setupStep3}</li>
            <li>{t.editions.setupStep4}</li>
          </ol>
          <div class="setup-actions">
            <button type="button" class="btn btn-secondary" onclick={openHorizonSite}>
              <ExternalLink size={16} /> {t.editions.setupOpenSite}
            </button>
            <button type="button" class="btn btn-primary" onclick={recheckHorizon} disabled={rechecking}>
              <RefreshCw size={16} class={rechecking ? 'spin' : ''} />
              {rechecking ? t.editions.setupRechecking : t.editions.setupRecheck}
            </button>
          </div>
          <p class="muted setup-note">{t.editions.setupNote}</p>
        </div>
      </div>
    {/if}

    {#if steps.length > 0}
      <footer class="wiz-foot">
        <button type="button" class="btn btn-ghost" onclick={back}>
          <ArrowLeft size={16} /> {step === 0 ? t.instance.back : t.common.back}
        </button>
        <div class="wiz-foot-right">
          {#if step < steps.length - 1}
            <button type="button" class="btn btn-primary btn-lg" onclick={next} disabled={!canNext}>
              {t.common.next} <ArrowRight size={17} />
            </button>
          {:else}
            <button
              type="button"
              class="btn btn-primary btn-lg"
              onclick={next}
              disabled={creating || (isJava ? !loaderReady : !horizonReady)}
            >
              {#if creating}<Loader2 size={17} class="spin" />{:else}<Plus size={18} />{/if}
              {creating ? t.wizard.creating : t.wizard.create}
            </button>
          {/if}
        </div>
      </footer>
    {/if}
  </div>
</div>

<style>
  .wizard {
    max-width: 1060px;
    padding-bottom: 20px;
  }
  .wiz-head {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    margin-bottom: 18px;
  }
  .wiz-head > .btn {
    margin-left: -10px;
    height: 28px;
    padding: 0 8px;
    font-size: 12.5px;
    border-radius: var(--radius-xs);
  }
  .wiz-title h1 {
    font-size: 26px;
  }
  .wiz-title p {
    font-size: 12.5px;
    margin-top: 2px;
  }
  .stepper {
    list-style: none;
    margin: 0 0 24px;
    padding: 0;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .stepper li {
    display: flex;
    align-items: center;
    gap: 10px;
    flex: 1;
  }
  .stepper li:last-child {
    flex: none;
  }
  .step-btn {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    white-space: nowrap;
  }
  .step-dot {
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-size: 12px;
    font-weight: 700;
    background: var(--surface-2);
    color: var(--text-muted);
    border: 1px solid var(--border);
    transition:
      background-color var(--dur-base) var(--ease-out),
      color var(--dur-base) var(--ease-out),
      transform var(--dur-base) var(--ease-spring),
      border-color var(--dur-base) var(--ease-out);
  }
  .step-label {
    font-size: 13px;
    font-weight: 600;
    color: var(--text-muted);
  }
  .stepper li.active .step-dot {
    background: var(--grad-accent);
    color: var(--accent-contrast);
    border-color: transparent;
    box-shadow: 0 0 0 4px var(--accent-soft);
    transform: scale(1.06);
  }
  .stepper li.active .step-label {
    color: var(--text);
  }
  .stepper li.done .step-dot {
    background: var(--success-soft);
    color: var(--success);
    border-color: color-mix(in srgb, var(--success) 40%, transparent);
  }
  .stepper li.done .step-label {
    color: var(--text-2);
  }
  .step-line {
    flex: 1;
    height: 2px;
    border-radius: 2px;
    background: var(--surface-3);
    position: relative;
    overflow: hidden;
  }
  .step-line::after {
    content: '';
    position: absolute;
    inset: 0;
    background: var(--grad-accent);
    transform: scaleX(0);
    transform-origin: left center;
    transition: transform var(--dur-slow) var(--ease-out);
  }
  .step-line.filled::after {
    transform: scaleX(1);
  }

  .pane-head {
    margin-bottom: 16px;
  }
  .pane-head p {
    margin-top: 4px;
    font-size: 13.5px;
  }

  /* Version step */
  .version-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: 18px;
    align-items: start;
  }
  .version-picker {
    padding: 14px;
    min-width: 0;
  }
  .picker-tools {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }
  .picker-search {
    position: relative;
    flex: 1 1 200px;
    display: flex;
    align-items: center;
  }
  .picker-search > :global(svg) {
    position: absolute;
    left: 11px;
    color: var(--text-muted);
    pointer-events: none;
  }
  .picker-search .input {
    padding-left: 34px;
    height: 36px;
  }
  .filter-chips {
    display: flex;
    gap: 6px;
  }
  .snapshot-note {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--gold);
    margin-bottom: 8px;
  }
  .v-list {
    position: relative;
    height: 372px;
    overflow-y: auto;
    padding-right: 4px;
    outline: none;
  }
  .v-list:focus-visible {
    box-shadow: inset 0 0 0 2px var(--accent);
    border-radius: var(--radius-sm);
  }
  .v-inner {
    position: relative;
  }
  .v-slice {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    will-change: transform;
  }
  .v-row {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid transparent;
    text-align: left;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      border-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-spring);
  }
  .v-row:hover {
    background: var(--surface-2);
    transform: translateX(2px);
  }
  .v-row.selected {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }
  .radio-dot {
    width: 16px;
    height: 16px;
    flex: none;
    border-radius: 50%;
    border: 2px solid var(--border-strong);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      box-shadow var(--dur-fast) var(--ease-out);
  }
  .v-row.selected .radio-dot {
    border-color: var(--accent);
    box-shadow:
      inset 0 0 0 3px var(--surface-0),
      inset 0 0 0 10px var(--accent);
  }
  .v-name {
    font-weight: 600;
    font-size: 13.5px;
    font-family: var(--font-display);
  }
  .v-type {
    text-transform: capitalize;
  }
  .v-type.snap {
    background: var(--gold-soft);
    color: var(--gold);
    border-color: color-mix(in srgb, var(--gold) 30%, transparent);
  }
  .v-date {
    margin-left: auto;
    font-size: 12px;
    white-space: nowrap;
  }
  .v-skeletons {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .v-error,
  .v-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 300px;
    text-align: center;
    color: var(--warning);
    font-size: 13px;
  }
  .v-empty {
    color: var(--text-muted);
  }
  .v-error .small {
    font-size: 11.5px;
    max-width: 340px;
    overflow-wrap: anywhere;
  }
  .side-card {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .side-art {
    display: grid;
    place-items: center;
    height: 92px;
    margin-bottom: 10px;
    border-radius: var(--radius-md);
    background:
      radial-gradient(160px 90px at 50% 40%, var(--accent-soft), transparent 70%),
      var(--surface-inset);
  }
  .side-version {
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.02em;
    margin-top: 2px;
  }
  .side-date {
    font-size: 12.5px;
  }
  .side-facts {
    margin: 14px 0 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .side-facts > div {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    font-size: 12.5px;
  }
  .side-facts dt {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-muted);
  }
  .side-facts dd {
    margin: 0;
    font-weight: 600;
  }
  .side-hint {
    margin-top: 12px;
    font-size: 12px;
    line-height: 1.5;
  }

  /* Loader step */
  .loader-grid {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 12px;
    margin-bottom: 18px;
  }
  .loader-card {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 16px 14px 14px;
    text-align: left;
    border-radius: var(--radius-lg);
    background: linear-gradient(180deg, var(--surface-1), var(--surface-0));
    border: 1px solid var(--border);
    box-shadow: var(--shadow-1);
    transition:
      transform var(--dur-base) var(--ease-spring),
      border-color var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
  }
  .loader-card:hover {
    transform: translate3d(0, -3px, 0);
    border-color: var(--border-strong);
  }
  .loader-card.selected {
    border-color: var(--accent);
    box-shadow:
      0 0 0 3px var(--accent-soft),
      var(--shadow-2);
  }
  .loader-glyph {
    font-size: 24px;
    width: 44px;
    height: 44px;
    display: grid;
    place-items: center;
    border-radius: 13px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .loader-name {
    font-family: var(--font-display);
    font-weight: 600;
    font-size: 15px;
    margin-top: 4px;
  }
  .loader-text {
    font-size: 12px;
    line-height: 1.4;
  }
  .loader-check {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--accent);
    color: var(--accent-contrast);
    opacity: 0;
    transform: scale(0.5);
    transition:
      opacity var(--dur-fast) var(--ease-out),
      transform var(--dur-base) var(--ease-spring);
  }
  .loader-card.selected .loader-check {
    opacity: 1;
    transform: scale(1);
  }
  .loader-detail {
    padding: 18px 20px;
    min-height: 92px;
    display: flex;
    align-items: center;
  }
  .ld-row,
  .ld-error {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    color: var(--accent-2);
  }
  .ld-error {
    color: var(--warning);
  }
  .ld-error .ld-title {
    color: var(--text);
  }
  .ld-title {
    font-weight: 600;
    font-size: 14px;
  }
  .ld-text {
    font-size: 12.5px;
    margin-top: 2px;
    line-height: 1.45;
  }
  .ld-select-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
  }
  .ld-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .ld-select-box {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 380px;
  }
  .ld-icon {
    width: 40px;
    height: 40px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 12px;
    background: var(--accent-soft);
    color: var(--accent-2);
  }

  /* Details step */
  .details-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 300px;
    gap: 18px;
    align-items: start;
  }
  .form-card {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .field-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .field-hint {
    font-size: 11.5px;
  }
  .icon-grid {
    display: grid;
    grid-template-columns: repeat(8, minmax(0, 1fr));
    gap: 6px;
  }
  .icon-option {
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    font-size: 18px;
    border-radius: 10px;
    background: var(--surface-inset);
    border: 1px solid var(--border);
    transition:
      transform var(--dur-fast) var(--ease-spring),
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out);
  }
  .icon-option:hover {
    transform: translateY(-1px) scale(1.05);
  }
  .icon-option.selected {
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }
  .swatches {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .swatch {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 2px solid transparent;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.2);
    transition:
      transform var(--dur-fast) var(--ease-spring),
      box-shadow var(--dur-fast) var(--ease-out);
  }
  .swatch:hover {
    transform: scale(1.1);
  }
  .swatch.selected {
    box-shadow:
      0 0 0 2px var(--surface-0),
      0 0 0 4px var(--accent-2);
  }
  .two-col {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }
  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .mem-readout {
    font-size: 12.5px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .range {
    width: 100%;
    appearance: none;
    height: 6px;
    border-radius: 999px;
    background: linear-gradient(
      90deg,
      var(--accent) 0%,
      var(--accent-2) var(--fill, 0%),
      var(--surface-3) var(--fill, 0%)
    );
    outline-offset: 6px;
  }
  .range::-webkit-slider-thumb {
    appearance: none;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    border: 2px solid var(--accent);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.4);
    cursor: grab;
  }
  .summary-card {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    position: sticky;
    top: 12px;
  }
  .sum-banner {
    height: 84px;
    border-radius: var(--radius-md);
    display: grid;
    place-items: center;
    margin: 8px 0 6px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16);
  }
  .sum-glyph {
    font-size: 40px;
    filter: drop-shadow(0 8px 14px rgba(0, 0, 0, 0.35));
    transform: rotate(-4deg);
  }
  .sum-name {
    font-size: 18px;
    overflow-wrap: anywhere;
  }
  .sum-list {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
    font-size: 12.5px;
  }
  .sum-list li {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    padding-bottom: 7px;
    border-bottom: 1px dashed var(--border);
  }
  .sum-list li span:last-child {
    font-weight: 600;
    text-align: right;
  }
  .sum-note {
    font-size: 12px;
    line-height: 1.5;
    margin-top: 10px;
  }

  .wiz-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 24px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
  }
  .wiz-foot-right {
    display: flex;
    gap: 10px;
  }
  /* Edition picker */
  .edition-strip {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 18px;
    flex-wrap: wrap;
  }
  .edition-strip-label {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .edition-grid {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .edition-card {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    height: 42px;
    padding: 0 14px 0 10px;
    border-radius: var(--radius-full);
    background: var(--surface-1);
    border: 1px solid var(--border);
    color: var(--text-2);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out),
      box-shadow var(--dur-fast) var(--ease-out);
  }
  .edition-card:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .edition-card.soon {
    border-style: dashed;
  }
  .edition-card.soon.selected {
    border-style: solid;
  }
  .edition-card.selected {
    color: var(--text);
    border-color: var(--accent);
    background: var(--accent-soft);
    box-shadow: 0 0 0 3px var(--accent-softer);
  }
  .edition-glyph {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    font-size: 15px;
    border-radius: 50%;
    background: var(--surface-2);
  }
  .edition-name {
    font-weight: 600;
    font-size: 13px;
  }
  .edition-soon {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 12px;
    padding: 46px 24px;
  }
  .soon-glyph {
    width: 76px;
    height: 76px;
    display: grid;
    place-items: center;
    font-size: 38px;
    border-radius: 22px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .soon-text {
    max-width: 460px;
    line-height: 1.6;
  }
  .setup-steps {
    margin: 0;
    padding-left: 20px;
    max-width: 520px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    text-align: left;
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.5;
  }
  .setup-steps li::marker {
    color: var(--accent-2);
    font-weight: 700;
  }
  .setup-actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
  }
  .setup-note {
    max-width: 520px;
    font-size: 12px;
    line-height: 1.55;
  }
  .horizon-box {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: var(--accent-soft);
    border: 1px solid color-mix(in srgb, var(--accent) 28%, transparent);
  }
  .hbox-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 600;
    font-size: 13px;
  }
  .hbox-title :global(svg) {
    color: var(--accent-2);
    flex: none;
  }
  .hbox-path {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 11.5px;
  }
  .hbox-path code {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11px;
    overflow-wrap: anywhere;
    color: var(--text-2);
  }
  .hbox-note {
    font-size: 12px;
    line-height: 1.45;
  }

  @media (max-width: 1000px) {
    .loader-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
    .version-layout,
    .details-layout {
      grid-template-columns: 1fr;
    }
    .summary-card {
      position: static;
    }
  }
  @media (max-width: 720px) {
    .loader-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
