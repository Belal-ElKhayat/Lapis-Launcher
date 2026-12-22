<script lang="ts">
  import {
    Settings as SettingsIcon,
    Palette,
    Coffee,
    Download,
    FolderTree,
    FlaskConical,
    Info,
    Check,
    Copy,
    RotateCcw,
    FolderOpen,
    RefreshCw,
    ShieldCheck,
    Sparkles,
    Cpu,
    Lock,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t, fmt } from '../i18n';
  import { ACCENT_SWATCHES, errorMessage } from '../format';
  import { copyText } from '../api/ipc';
  import { openDataFile } from '../api/instances';
  import { toasts } from '../stores/toasts.svelte';
  import Switch from '../components/Switch.svelte';
  import Gem from '../components/Gem.svelte';

  let { section }: { section?: string } = $props();

  type SectionId = 'general' | 'appearance' | 'java' | 'downloads' | 'paths' | 'advanced' | 'about';
  const SECTION_IDS: SectionId[] = ['general', 'appearance', 'java', 'downloads', 'paths', 'advanced', 'about'];
  let active = $state<SectionId>('general');
  // Follow the route, including deep links and hash-only navigation.
  $effect(() => {
    if (section && SECTION_IDS.includes(section as SectionId) && section !== active) {
      active = section as SectionId;
    }
  });
  let copiedPath = $state<string | null>(null);

  const navItems = [
    { id: 'general', label: t.settings.sections.general, icon: SettingsIcon },
    { id: 'appearance', label: t.settings.sections.appearance, icon: Palette },
    { id: 'java', label: t.settings.sections.java, icon: Coffee },
    { id: 'downloads', label: t.settings.sections.downloads, icon: Download },
    { id: 'paths', label: t.settings.sections.paths, icon: FolderTree },
    { id: 'advanced', label: t.settings.sections.advanced, icon: FlaskConical },
    { id: 'about', label: t.settings.sections.about, icon: Info },
  ] as const;

  function setSection(id: SectionId) {
    active = id;
    router.navigate({ name: 'settings', section: id }, { replace: true });
  }

  const themePreviews: Record<string, { bg: string; surface: string; accent: string; gold: string; text: string }> = {
    lapis: { bg: '#0a1024', surface: '#152042', accent: '#3d6bff', gold: '#f4c35a', text: '#eef2ff' },
    midnight: { bg: '#0d0b1e', surface: '#1b1738', accent: '#8b7bff', gold: '#ffd166', text: '#f1eeff' },
    ember: { bg: '#170f0d', surface: '#2a1c18', accent: '#ff7a45', gold: '#ffc857', text: '#fff3ea' },
    daylight: { bg: '#f7f8fd', surface: '#e3e9f7', accent: '#2f5cf0', gold: '#b47a10', text: '#111936' },
  };
  const themeNames: Record<string, { name: string; text: string }> = {
    lapis: { name: t.settings.appearance.themeLapis, text: t.settings.appearance.themeLapisText },
    midnight: { name: t.settings.appearance.themeMidnight, text: t.settings.appearance.themeMidnightText },
    ember: { name: t.settings.appearance.themeEmber, text: t.settings.appearance.themeEmberText },
    daylight: { name: t.settings.appearance.themeDaylight, text: t.settings.appearance.themeDaylightText },
  };
  const animLabels: Record<string, string> = {
    full: t.settings.appearance.animFull,
    reduced: t.settings.appearance.animReduced,
    off: t.settings.appearance.animOff,
  };

  function previewFor(theme: string) {
    return themePreviews[theme] ?? themePreviews.lapis;
  }

  async function copyPath(path: string | null | undefined) {
    if (!path) return;
    const ok = await copyText(path);
    if (ok) {
      copiedPath = path;
      setTimeout(() => {
        if (copiedPath === path) copiedPath = null;
      }, 1600);
    } else {
      toasts.error(t.toasts.clipboardError);
    }
  }

  async function openDataFolder() {
    if (!app.paths) return;
    try {
      await openDataFile(app.paths.dataDir);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e));
    }
  }

  async function resetWelcome() {
    await app.saveSettings({ onboardingDone: false });
    toasts.success(t.common.saved);
  }

  const visibleEditions = $derived(
    app.editions.filter(
      (e) => e.implemented || e.available || !e.experimental || app.settings.experimentalEditions
    )
  );

  function editionBadge(ed: { state: string; available: boolean }): string {
    if (ed.state === 'ready' || ed.available) return t.settings.advanced.editionAvailable;
    if (ed.state === 'needs-setup' || ed.state === 'not-installed') return t.settings.advanced.editionSetup;
    return t.settings.advanced.editionStub;
  }

  const javaSourceLabel = (source: string): string => {
    switch (source) {
      case 'JAVA_HOME':
        return 'JAVA_HOME';
      case 'PATH':
        return 'PATH';
      case 'managed':
        return t.settings.java.managed;
      case 'registry':
        return 'Windows registry';
      case 'common-dirs':
        return 'Common folders';
      default:
        return source;
    }
  };
</script>

<div class="screen">
  <div class="screen-inner">
    <header class="screen-header">
      <div>
        <h1>{t.settings.title}</h1>
        <p class="muted set-sub">{t.settings.subtitle}</p>
      </div>
    </header>

    <div class="set-layout">
      <nav class="set-nav card" aria-label={t.settings.title}>
        {#each navItems as item (item.id)}
          <button
            type="button"
            class="set-nav-item"
            class:active={active === item.id}
            aria-current={active === item.id ? 'true' : undefined}
            onclick={() => setSection(item.id)}
          >
            <item.icon size={16} />
            <span>{item.label}</span>
          </button>
        {/each}
      </nav>

      <div class="set-content">
        {#if active === 'general'}
          <section class="card set-card fade-in">
            <h2>{t.settings.general.title}</h2>
            <div class="toggle-row">
              <div>
                <p class="row-title">{t.settings.general.showSnapshots}</p>
                <p class="muted row-desc">{t.settings.general.showSnapshotsText}</p>
              </div>
              <Switch checked={app.settings.showSnapshots} onChange={(v) => app.saveSettings({ showSnapshots: v })} label={t.settings.general.showSnapshots} />
            </div>
            <div class="toggle-row">
              <div>
                <p class="row-title">{t.settings.general.hideOnLaunch}</p>
                <p class="muted row-desc">{t.settings.general.hideOnLaunchText}</p>
              </div>
              <Switch checked={app.settings.hideOnLaunch} onChange={(v) => app.saveSettings({ hideOnLaunch: v })} label={t.settings.general.hideOnLaunch} />
            </div>
            <div class="toggle-row">
              <div>
                <p class="row-title">{t.settings.general.confirmDelete}</p>
                <p class="muted row-desc">{t.settings.general.confirmDeleteText}</p>
              </div>
              <Switch checked={app.settings.confirmDelete} onChange={(v) => app.saveSettings({ confirmDelete: v })} label={t.settings.general.confirmDelete} />
            </div>
            <div class="toggle-row">
              <div>
                <p class="row-title">{t.settings.general.showSplash}</p>
                <p class="muted row-desc">{t.settings.general.showSplashText}</p>
              </div>
              <Switch checked={app.settings.showSplash} onChange={(v) => app.saveSettings({ showSplash: v })} label={t.settings.general.showSplash} />
            </div>
            <div class="row-action">
              <div>
                <p class="row-title">{t.settings.general.onboarding}</p>
                <p class="muted row-desc">{t.settings.general.onboardingText}</p>
              </div>
              <button type="button" class="btn btn-secondary btn-sm" onclick={resetWelcome}>{t.settings.general.onboardingReset}</button>
            </div>
          </section>
        {:else if active === 'appearance'}
          <section class="card set-card fade-in">
            <h2>{t.settings.appearance.title}</h2>
            <div>
              <p class="row-title">{t.settings.appearance.theme}</p>
              <p class="muted row-desc">{t.settings.appearance.themeText}</p>
              <div class="theme-grid" role="radiogroup" aria-label={t.settings.appearance.theme}>
                {#each app.themes as theme (theme)}
                  {@const p = previewFor(theme)}
                  {@const meta = themeNames[theme] ?? { name: theme, text: '' }}
                  <button
                    type="button"
                    role="radio"
                    aria-checked={app.settings.theme === theme}
                    class="theme-card"
                    class:selected={app.settings.theme === theme}
                    onclick={() => app.saveSettings({ theme })}
                  >
                    <span class="theme-preview" style="background:{p.bg}">
                      <span class="tp-side" style="background:{p.surface}">
                        <i style="background:{p.accent}"></i>
                        <i style="background:{p.surface}"></i>
                        <i style="background:{p.surface}"></i>
                      </span>
                      <span class="tp-main">
                        <i class="tp-bar" style="background:{p.surface}"></i>
                        <i class="tp-accent" style="background:{p.accent}"></i>
                        <i class="tp-gold" style="background:{p.gold}"></i>
                        <i class="tp-line" style="background:{p.text}"></i>
                      </span>
                    </span>
                    <span class="theme-name">{meta.name}</span>
                    <span class="muted theme-text">{meta.text}</span>
                    <span class="theme-check" aria-hidden="true"><Check size={13} /></span>
                  </button>
                {/each}
              </div>
            </div>
            <hr class="divider" />
            <div>
              <p class="row-title">{t.settings.appearance.accent}</p>
              <p class="muted row-desc">{t.settings.appearance.accentText}</p>
              <div class="accent-row">
                <button
                  type="button"
                  class="accent-reset"
                  class:selected={app.settings.accent == null}
                  onclick={() => app.saveSettings({ accent: null })}
                >
                  <RotateCcw size={13} /> {t.settings.appearance.accentReset}
                </button>
                {#each ACCENT_SWATCHES as color}
                  <button
                    type="button"
                    class="swatch"
                    class:selected={app.settings.accent === color}
                    style="background:{color}"
                    onclick={() => app.saveSettings({ accent: color })}
                    aria-label={color}
                    aria-pressed={app.settings.accent === color}
                    title={color}
                  ></button>
                {/each}
              </div>
            </div>
            <hr class="divider" />
            <div>
              <p class="row-title">{t.settings.appearance.animations}</p>
              <p class="muted row-desc">{t.settings.appearance.animationsText}</p>
              <div class="anim-row">
                <div class="segmented" role="radiogroup" aria-label={t.settings.appearance.animations}>
                  {#each app.animationLevels as level (level)}
                    <button
                      type="button"
                      role="radio"
                      aria-checked={app.settings.animations === level}
                      class="seg-btn"
                      class:active={app.settings.animations === level}
                      onclick={() => app.saveSettings({ animations: level })}
                    >
                      {animLabels[level] ?? level}
                    </button>
                  {/each}
                </div>
                <div class="anim-demo" aria-hidden="true" data-level={app.motion}>
                  <span class="demo-dot d1"></span>
                  <span class="demo-dot d2"></span>
                  <span class="demo-dot d3"></span>
                  <span class="demo-label muted">{t.settings.appearance.animPreview}</span>
                </div>
              </div>
            </div>
            <hr class="divider" />
            <div class="row-action">
              <div>
                <p class="row-title">{t.settings.appearance.language}</p>
                <p class="muted row-desc">{t.settings.appearance.languageText}</p>
              </div>
              <select class="select lang-select" disabled aria-label={t.settings.appearance.language}>
                <option>English</option>
              </select>
            </div>
          </section>
        {:else if active === 'java'}
          <section class="card set-card fade-in">
            <div class="card-head-row">
              <h2>{t.settings.java.title}</h2>
              <button type="button" class="btn btn-secondary btn-sm" onclick={() => app.refreshJava()}>
                <RefreshCw size={14} /> {t.settings.java.refresh}
              </button>
            </div>
            <div>
              <p class="row-title">{t.settings.java.detected}</p>
              <p class="muted row-desc">{t.settings.java.detectedText}</p>
            </div>
            {#if app.java.length === 0}
              <div class="inline-empty">
                <Coffee size={22} />
                <div>
                  <p class="row-title">{t.settings.java.none}</p>
                  <p class="muted row-desc">{t.settings.java.noneText}</p>
                </div>
              </div>
            {:else}
              <ul class="java-list">
                {#each app.java as j, i (j.path)}
                  <li class="java-row stagger-item" style="--i:{i}">
                    <span class="java-badge"><Cpu size={16} /></span>
                    <div class="java-copy">
                      <p class="java-title">
                        {fmt(t.settings.java.major, { n: j.major })}
                        <span class="badge badge-accent">{j.version}</span>
                        {#if j.arch}<span class="badge">{j.arch}</span>{/if}
                        {#if j.managed}<span class="badge badge-gold">{t.settings.java.managed}</span>{/if}
                      </p>
                      <p class="muted java-path mono">{j.path}</p>
                      <p class="muted java-meta">{j.vendor ?? t.common.unknown} · {javaSourceLabel(j.source)}</p>
                    </div>
                  </li>
                {/each}
              </ul>
            {/if}
            <hr class="divider" />
            <div>
              <label class="row-title" for="default-java">{t.settings.java.defaultJava}</label>
              <p class="muted row-desc">{t.settings.java.defaultJavaText}</p>
              <select
                id="default-java"
                class="select default-java-select"
                value={app.settings.defaultJavaPath ?? ''}
                onchange={(e) => app.saveSettings({ defaultJavaPath: (e.currentTarget as HTMLSelectElement).value || null })}
              >
                <option value="">{t.settings.java.auto}</option>
                {#each app.java as j (j.path)}
                  <option value={j.path}>Java {j.major} · {j.vendor ?? j.source} · {j.path}</option>
                {/each}
              </select>
              <p class="muted row-desc java-note"><Coffee size={13} /> {t.settings.java.usedFor}</p>
            </div>
          </section>
        {:else if active === 'downloads'}
          <section class="card set-card fade-in">
            <h2>{t.settings.downloads.title}</h2>
            <div>
              <div class="label-row">
                <p class="row-title">{t.settings.downloads.concurrency}</p>
                <span class="value-pill">{fmt(t.settings.downloads.concurrencyValue, { n: app.settings.downloadConcurrency })}</span>
              </div>
              <p class="muted row-desc">{t.settings.downloads.concurrencyText}</p>
              <input
                class="range"
                type="range"
                min="1"
                max="32"
                step="1"
                value={app.settings.downloadConcurrency}
                style="--fill:{((app.settings.downloadConcurrency - 1) / 31) * 100}%"
                aria-label={t.settings.downloads.concurrency}
                onchange={(e) => app.saveSettings({ downloadConcurrency: Number((e.currentTarget as HTMLInputElement).value) })}
              />
              <div class="range-scale muted"><span>1</span><span>8</span><span>16</span><span>32</span></div>
            </div>
            <div class="info-tile">
              <span class="tile-icon"><ShieldCheck size={18} /></span>
              <div>
                <p class="row-title">{t.settings.downloads.verify}</p>
                <p class="muted row-desc">{t.settings.downloads.verifyText}</p>
              </div>
            </div>
            <div class="info-tile">
              <span class="tile-icon"><FolderTree size={18} /></span>
              <div>
                <p class="row-title">{t.settings.downloads.cache}</p>
                <p class="muted row-desc">{t.settings.downloads.cacheText}</p>
              </div>
            </div>
          </section>
        {:else if active === 'paths'}
          <section class="card set-card fade-in">
            <h2>{t.settings.paths.title}</h2>
            {#if app.paths}
              <ul class="path-list">
                {#each [
                  { label: t.settings.paths.data, value: app.paths.dataDir },
                  { label: t.settings.paths.config, value: app.paths.configDir },
                  { label: t.settings.paths.cache, value: app.paths.cacheDir },
                  { label: t.settings.paths.database, value: app.paths.dbPath },
                ] as row (row.label)}
                  <li class="path-row">
                    <div class="path-copy">
                      <span class="path-label muted">{row.label}</span>
                      <span class="path-value mono">{row.value}</span>
                    </div>
                    <button
                      type="button"
                      class="btn btn-ghost btn-icon btn-sm"
                      onclick={() => copyPath(row.value)}
                      title={t.settings.paths.copyPath}
                      aria-label="{t.settings.paths.copyPath}: {row.label}"
                    >
                      {#if copiedPath === row.value}<Check size={15} />{:else}<Copy size={15} />{/if}
                    </button>
                  </li>
                {/each}
              </ul>
              <div class="portable-row">
                <p class="row-title">{t.settings.paths.portable}</p>
                <p class="muted row-desc">{app.paths.portable ? t.settings.paths.portableOn : t.settings.paths.portableOff}</p>
              </div>
              <button type="button" class="btn btn-secondary" onclick={openDataFolder}>
                <FolderOpen size={15} /> {t.settings.paths.openData}
              </button>
            {:else}
              <p class="muted">{t.common.loading}</p>
            {/if}
          </section>
        {:else if active === 'advanced'}
          <section class="card set-card fade-in">
            <h2>{t.settings.advanced.title}</h2>
            <div class="toggle-row">
              <div>
                <p class="row-title"><FlaskConical size={14} /> {t.settings.advanced.experimental}</p>
                <p class="muted row-desc">{t.settings.advanced.experimentalText}</p>
              </div>
              <Switch
                checked={app.settings.experimentalEditions}
                onChange={(v) => app.saveSettings({ experimentalEditions: v })}
                label={t.settings.advanced.experimental}
              />
            </div>
            <hr class="divider" />
            <div>
              <p class="row-title">{t.settings.advanced.editions}</p>
              <ul class="edition-list">
                {#each visibleEditions as ed (ed.id)}
                  <li class="edition-row" class:stub={ed.state !== 'ready' && !ed.available}>
                    <span class="edition-icon">
                      {#if ed.state === 'ready' || ed.available}<Sparkles size={16} />{:else}<Lock size={16} />{/if}
                    </span>
                    <div class="edition-copy">
                      <p class="edition-name">{ed.displayName}</p>
                      <p class="muted edition-meta">{ed.detail ?? ed.id}</p>
                    </div>
                    <span
                      class="badge"
                      class:badge-success={ed.state === 'ready' || ed.available}
                      class:badge-gold={ed.state !== 'ready' && !ed.available}
                    >
                      {editionBadge(ed)}
                    </span>
                  </li>
                {/each}
              </ul>
            </div>
            <hr class="divider" />
            <div>
              <p class="row-title">{t.settings.advanced.jvmPresets}</p>
              <p class="muted row-desc">{t.settings.advanced.jvmPresetsText}</p>
              <div class="preset-chips">
                {#each app.jvmPresets as p (p)}
                  <span class="badge badge-accent">{p}</span>
                {/each}
              </div>
            </div>
          </section>
        {:else if active === 'about'}
          <section class="card set-card about-card fade-in">
            <div class="about-head">
              <Gem size={72} shimmer />
              <div>
                <h2>{app.displayName}</h2>
                <p class="muted">{fmt(t.settings.about.version, { version: app.version })}</p>
                <p class="muted about-built">{t.settings.about.builtWith}</p>
              </div>
            </div>
            <div class="disclaimer-box">
              <p class="disclaimer-title">{t.settings.about.disclaimerTitle}</p>
              <p>{app.disclaimer}</p>
            </div>
            <div class="about-grid">
              <div>
                <p class="row-title">{t.settings.about.privacyTitle}</p>
                <p class="muted row-desc">{t.settings.about.privacy}</p>
              </div>
              <div>
                <p class="row-title">{t.settings.about.creditsTitle}</p>
                <p class="muted row-desc">{t.settings.about.credits}</p>
              </div>
              <div>
                <p class="row-title">{t.settings.about.licensesTitle}</p>
                <p class="muted row-desc">{t.settings.about.licenses}</p>
              </div>
            </div>
          </section>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .set-sub {
    margin-top: 4px;
  }
  .set-layout {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr);
    gap: 20px;
    align-items: start;
  }
  .set-nav {
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    position: sticky;
    top: 0;
  }
  .set-nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 38px;
    padding: 0 11px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
    font-size: 13.5px;
    font-weight: 500;
    text-align: left;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .set-nav-item:hover {
    background: var(--surface-2);
    color: var(--text);
  }
  .set-nav-item.active {
    background: var(--accent-soft);
    color: var(--text);
  }
  .set-nav-item.active :global(svg) {
    color: var(--accent-2);
  }
  .set-content {
    min-width: 0;
  }
  .set-card {
    padding: 22px 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .set-card h2 {
    font-size: 19px;
  }
  .row-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    font-size: 13.5px;
  }
  .row-desc {
    font-size: 12.5px;
    line-height: 1.5;
    margin-top: 3px;
  }
  .toggle-row,
  .row-action {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 18px;
  }
  .toggle-row + .toggle-row {
    padding-top: 14px;
    border-top: 1px solid var(--border);
  }
  .card-head-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .value-pill {
    font-size: 12px;
    font-weight: 700;
    padding: 2px 10px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .theme-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
    margin-top: 12px;
  }
  .theme-card {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 10px 10px 12px;
    text-align: left;
    border-radius: var(--radius-lg);
    background: var(--surface-1);
    border: 1px solid var(--border);
    transition:
      transform var(--dur-base) var(--ease-spring),
      border-color var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
  }
  .theme-card:hover {
    transform: translate3d(0, -2px, 0);
    border-color: var(--border-strong);
  }
  .theme-card.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }
  .theme-preview {
    display: flex;
    height: 76px;
    border-radius: 11px;
    overflow: hidden;
    margin-bottom: 9px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.08);
  }
  .tp-side {
    width: 26%;
    padding: 9px 6px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .tp-side i {
    display: block;
    height: 6px;
    border-radius: 3px;
    opacity: 0.9;
  }
  .tp-side i:first-child {
    height: 8px;
    margin-bottom: 3px;
  }
  .tp-main {
    flex: 1;
    padding: 10px 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    position: relative;
  }
  .tp-bar {
    height: 20px;
    border-radius: 6px;
    opacity: 0.85;
  }
  .tp-accent {
    width: 44px;
    height: 12px;
    border-radius: 999px;
  }
  .tp-gold {
    position: absolute;
    right: 10px;
    top: 22px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
  }
  .tp-line {
    width: 70%;
    height: 5px;
    border-radius: 3px;
    opacity: 0.45;
  }
  .theme-name {
    font-family: var(--font-display);
    font-weight: 600;
    font-size: 14px;
    padding: 0 3px;
  }
  .theme-text {
    font-size: 11.5px;
    line-height: 1.4;
    padding: 0 3px;
    margin-bottom: 2px;
  }
  .theme-check {
    position: absolute;
    top: 17px;
    right: 17px;
    width: 22px;
    height: 22px;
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
  .theme-card.selected .theme-check {
    opacity: 1;
    transform: scale(1);
  }
  .accent-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 11px;
  }
  .accent-reset {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 11px;
    border-radius: 999px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .accent-reset.selected {
    border-color: var(--accent);
    color: var(--accent-2);
    background: var(--accent-soft);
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
  .anim-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    margin-top: 11px;
    flex-wrap: wrap;
  }
  .segmented {
    display: inline-flex;
    padding: 3px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
    gap: 2px;
  }
  .seg-btn {
    height: 30px;
    padding: 0 14px;
    border-radius: 8px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--text-muted);
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .seg-btn:hover {
    color: var(--text);
  }
  .seg-btn.active {
    background: var(--accent-soft);
    color: var(--accent-2);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 35%, transparent);
  }
  .anim-demo {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 7px 12px;
    border-radius: 999px;
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .demo-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--accent-2);
    animation: demo-bounce 1.1s var(--ease-in-out) infinite;
  }
  .demo-dot.d2 {
    animation-delay: 0.14s;
    background: var(--accent);
  }
  .demo-dot.d3 {
    animation-delay: 0.28s;
    background: var(--gold);
  }
  @keyframes demo-bounce {
    0%,
    100% {
      transform: translateY(0) scale(0.9);
      opacity: 0.6;
    }
    50% {
      transform: translateY(-5px) scale(1.1);
      opacity: 1;
    }
  }
  .demo-label {
    font-size: 11px;
    margin-left: 4px;
  }
  .lang-select {
    width: 150px;
    height: 34px;
    font-size: 13px;
  }
  .inline-empty {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px dashed var(--border-strong);
    color: var(--accent-2);
  }
  .java-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .java-row {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 11px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .java-badge {
    width: 36px;
    height: 36px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 11px;
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .java-copy {
    min-width: 0;
    flex: 1;
  }
  .java-title {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    font-weight: 600;
    font-size: 13.5px;
  }
  .java-path {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
    margin-top: 4px;
    overflow-wrap: anywhere;
  }
  .java-meta {
    font-size: 11.5px;
    margin-top: 3px;
  }
  .default-java-select {
    margin-top: 10px;
    max-width: 560px;
  }
  .java-note {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin-top: 10px;
  }
  .range {
    width: 100%;
    margin-top: 12px;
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
  .range-scale {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    margin-top: 6px;
  }
  .info-tile {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 13px 14px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .tile-icon {
    width: 36px;
    height: 36px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 11px;
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .path-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .path-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 10px 9px 13px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .path-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
    gap: 2px;
  }
  .path-label {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .path-value {
    font-size: 12px;
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .mono {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
  }
  .portable-row {
    padding: 2px 0;
  }
  .edition-list {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .edition-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .edition-row.stub {
    border-style: dashed;
  }
  .edition-icon {
    width: 34px;
    height: 34px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .edition-row:not(.stub) .edition-icon {
    background: var(--success-soft);
    color: var(--success);
  }
  .edition-copy {
    flex: 1;
    min-width: 0;
  }
  .edition-name {
    font-weight: 600;
    font-size: 13.5px;
  }
  .edition-meta {
    font-size: 11.5px;
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    margin-top: 1px;
  }
  .preset-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .about-card {
    gap: 18px;
  }
  .about-head {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .about-head h2 {
    font-size: 24px;
  }
  .about-head p {
    font-size: 13px;
    margin-top: 2px;
  }
  .about-built {
    margin-top: 6px !important;
  }
  .disclaimer-box {
    padding: 14px 16px;
    border-radius: var(--radius-md);
    background: linear-gradient(180deg, var(--gold-soft), transparent), var(--surface-1);
    border: 1px solid color-mix(in srgb, var(--gold) 30%, transparent);
    font-size: 13px;
    line-height: 1.55;
    color: var(--text-2);
  }
  .disclaimer-title {
    font-size: 11px !important;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--gold) !important;
    margin-bottom: 5px;
  }
  .about-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 16px;
  }
  @media (max-width: 960px) {
    .set-layout {
      grid-template-columns: 1fr;
    }
    .set-nav {
      position: static;
      flex-direction: row;
      overflow-x: auto;
    }
    .set-nav-item {
      white-space: nowrap;
    }
    .theme-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
