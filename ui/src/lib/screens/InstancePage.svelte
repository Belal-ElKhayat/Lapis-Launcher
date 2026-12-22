<script lang="ts">
  import {
    ArrowLeft,
    FolderOpen,
    Copy,
    Download,
    Trash2,
    Star,
    LayoutDashboard,
    Package,
    Palette,
    Globe,
    Camera,
    Terminal,
    Settings2,
    Loader2,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t, fmt } from '../i18n';
  import {
    accentFor,
    bannerGradient,
    errorDetails,
    errorMessage,
    formatBytes,
    heroGlow,
    instanceKindLabel,
  } from '../format';
  import { toasts } from '../stores/toasts.svelte';
  import PlayButton from '../components/PlayButton.svelte';
  import Tabs from '../components/Tabs.svelte';
  import ProgressBar from '../components/ProgressBar.svelte';
  import Modal from '../components/Modal.svelte';
  import EmptyState from '../components/EmptyState.svelte';
  import OverviewTab from './instance/OverviewTab.svelte';
  import ModsTab from './instance/ModsTab.svelte';
  import FilesTab from './instance/FilesTab.svelte';
  import LogsTab from './instance/LogsTab.svelte';
  import SettingsTab from './instance/SettingsTab.svelte';
  import type { TabItem } from '../ui-types';
  import {
    deleteInstance,
    duplicateInstance,
    exportInstance,
    listMods,
    openInstanceFolder,
  } from '../api/instances';
  import { pickSavePath } from '../api/ipc';
  import type { ExportOptions } from '../api/types';

  let { id, tab = 'overview' }: { id: string; tab?: string } = $props();

  const instance = $derived(app.instances.find((i) => i.id === id));
  const isHorizon = $derived(instance?.edition === 'horizon');
  const isBedrock = $derived(instance?.edition === 'bedrock');
  const accent = $derived(instance ? accentFor(instance) : '#3d6bff');
  const validTabs = ['overview', 'mods', 'resourcepacks', 'worlds', 'screenshots', 'logs', 'settings'];
  let activeTab = $state('overview');
  let modsCount = $state<number | null>(null);
  let exportBusy = $state(false);
  let deleteOpen = $state(false);
  let deleting = $state(false);
  let wasFound = $state(false);

  $effect(() => {
    if (validTabs.includes(tab)) activeTab = tab;
  });

  $effect(() => {
    if (instance) wasFound = true;
  });

  const installTask = $derived(instance ? app.taskForInstance(instance.id, ['install']) : null);

  $effect(() => {
    if (!instance) return;
    const iid = instance.id;
    const rev = app.revisions.mods;
    if (rev < 0) return;
    void listMods(iid)
      .then((mods) => {
        modsCount = mods.length;
      })
      .catch(() => {
        modsCount = null;
      });
  });

  const tabs = $derived<TabItem[]>(
    instance && isBedrock
      ? [
          { id: 'overview', label: t.instance.tabs.overview, icon: LayoutDashboard },
          { id: 'settings', label: t.instance.tabs.settings, icon: Settings2 },
        ]
      : instance && instance.loader !== 'vanilla' && !isHorizon
      ? [
          { id: 'overview', label: t.instance.tabs.overview, icon: LayoutDashboard },
          { id: 'mods', label: t.instance.tabs.mods, icon: Package, count: modsCount },
          { id: 'resourcepacks', label: t.instance.tabs.resourcePacks, icon: Palette },
          { id: 'worlds', label: t.instance.tabs.worlds, icon: Globe },
          { id: 'screenshots', label: t.instance.tabs.screenshots, icon: Camera },
          { id: 'logs', label: t.instance.tabs.logs, icon: Terminal },
          { id: 'settings', label: t.instance.tabs.settings, icon: Settings2 },
        ]
      : [
          { id: 'overview', label: t.instance.tabs.overview, icon: LayoutDashboard },
          { id: 'resourcepacks', label: t.instance.tabs.resourcePacks, icon: Palette },
          { id: 'worlds', label: t.instance.tabs.worlds, icon: Globe },
          { id: 'screenshots', label: t.instance.tabs.screenshots, icon: Camera },
          { id: 'logs', label: t.instance.tabs.logs, icon: Terminal },
          { id: 'settings', label: t.instance.tabs.settings, icon: Settings2 },
        ]
  );

  function setTab(next: string) {
    if (!instance) return;
    activeTab = next;
    router.navigate({ name: 'instance', id: instance.id, tab: next }, { replace: true });
  }

  async function toggleFavorite() {
    if (!instance) return;
    await app.saveInstance({ ...instance, favorite: !instance.favorite });
  }

  async function openFolder() {
    if (!instance) return;
    try {
      await openInstanceFolder(instance.id);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    }
  }

  async function duplicate() {
    if (!instance) return;
    try {
      const copy = await duplicateInstance(instance.id);
      toasts.success(fmt(t.toasts.instanceDuplicated, { name: copy.name }));
      router.navigate({ name: 'instance', id: copy.id });
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    }
  }

  async function doExport() {
    if (!instance || exportBusy) return;
    const dest = await pickSavePath({
      title: t.instance.settings.export,
      defaultPath: `${instance.name.replace(/[\\/:*?"<>|]/g, '_')}.lapis.zip`,
      filters: [{ name: 'Lapis export', extensions: ['zip'] }],
    });
    if (!dest) return;
    exportBusy = true;
    const options: ExportOptions = {
      worlds: true,
      mods: true,
      config: true,
      resourcePacks: true,
      screenshots: false,
    };
    try {
      const summary = await exportInstance(instance.id, dest, options);
      toasts.success(fmt(t.toasts.exportDone, { n: summary.files }), summary.path);
    } catch (e) {
      toasts.error(t.toasts.exportFailed, errorMessage(e), errorDetails(e));
    } finally {
      exportBusy = false;
    }
  }

  function askDelete() {
    if (!instance) return;
    if (app.settings.confirmDelete) deleteOpen = true;
    else void confirmDelete();
  }

  async function confirmDelete() {
    if (!instance || deleting) return;
    deleting = true;
    const name = instance.name;
    const iid = instance.id;
    try {
      await deleteInstance(iid);
      deleteOpen = false;
      toasts.info(fmt(t.toasts.instanceDeleted, { name }));
      router.navigate({ name: 'library' });
    } catch (e) {
      toasts.error(t.toasts.instanceDeleteError, errorMessage(e), errorDetails(e));
    } finally {
      deleting = false;
    }
  }
</script>

{#if !instance}
  <div class="screen">
    <div class="screen-inner not-found-wrap">
      {#if wasFound || deleting}
        <div class="nf-card">
          <Loader2 class="spin" size={26} />
        </div>
      {:else}
        <EmptyState icon={Package} title={t.instance.notFound} text={t.instance.notFoundText}>
          <a class="btn btn-primary" href="#/library">{t.instance.back}</a>
        </EmptyState>
      {/if}
    </div>
  </div>
{:else}
  <div class="screen inst-screen">
    <div class="screen-inner">
      <header
        class="inst-hero"
        style="--hero-accent:{accent}; background: {heroGlow(accent)}, {bannerGradient(accent)}"
      >
        <div class="hero-grid" aria-hidden="true"></div>
        <div class="hero-top">
          <a class="back-link" href="#/library"><ArrowLeft size={14} /> {t.instance.back}</a>
          <div class="hero-tools">
            <button
              type="button"
              class="tool-chip"
              class:faved={instance.favorite}
              onclick={toggleFavorite}
              title={instance.favorite ? t.library.unfavorite : t.library.favorite}
              aria-label={instance.favorite ? t.library.unfavorite : t.library.favorite}
              aria-pressed={instance.favorite}
            >
              <Star size={16} fill={instance.favorite ? 'currentColor' : 'none'} />
            </button>
            {#if !isBedrock}
              <button
                type="button"
                class="tool-chip"
                onclick={openFolder}
                title={t.common.openFolder}
                aria-label={t.common.openFolder}
              >
                <FolderOpen size={16} />
              </button>
            {/if}
            <button
              type="button"
              class="tool-chip"
              onclick={duplicate}
              title={t.common.duplicate}
              aria-label={t.common.duplicate}
            >
              <Copy size={16} />
            </button>
            {#if !isBedrock}
              <button
                type="button"
                class="tool-chip"
                onclick={doExport}
                disabled={exportBusy}
                title={t.instance.settings.export}
                aria-label={t.instance.settings.export}
              >
                {#if exportBusy}<Loader2 size={16} class="spin" />{:else}<Download size={16} />{/if}
              </button>
            {/if}
            <button
              type="button"
              class="tool-chip danger"
              onclick={askDelete}
              title={t.common.delete}
              aria-label={t.common.delete}
            >
              <Trash2 size={16} />
            </button>
          </div>
        </div>
        <div class="hero-main">
          <span class="inst-glyph" aria-hidden="true">{instance.icon ?? '◆'}</span>
          <div class="inst-titles">
            <h1>{instance.name}</h1>
            <div class="inst-badges">
              <span class="glass-badge">{instanceKindLabel(instance)}</span>
              <span class="glass-badge">Minecraft {instance.mcVersion}</span>
              {#if isHorizon || isBedrock}<span class="glass-badge">{t.editions.experimental}</span>{/if}
              {#if !isHorizon && !isBedrock && instance.loaderVersion}<span class="glass-badge">{instance.loaderVersion}</span>{/if}
              {#if instance.group}<span class="glass-badge">{instance.group}</span>{/if}
            </div>
          </div>
          <div class="hero-cta">
            <PlayButton {instance} size="md" />
          </div>
        </div>
      </header>

      {#if installTask}
        {@const prog = app.progressFor(installTask.id)}
        <div class="install-strip">
          <div class="install-row">
            <Loader2 size={15} class="spin" />
            <span class="install-label">{prog?.label ?? installTask.label}</span>
            {#if prog}
              <span class="muted mono">{formatBytes(prog.bytesDone)} / {formatBytes(prog.bytesTotal)}</span>
            {/if}
            <span class="install-pct">{Math.round((prog?.fraction ?? 0) * 100)}%</span>
            <button type="button" class="btn btn-ghost btn-sm" onclick={() => app.cancelTask(installTask.id)}>
              {t.common.cancel}
            </button>
          </div>
          <ProgressBar value={prog?.fraction ?? 0} indeterminate={!prog} />
        </div>
      {/if}

      <div class="tabs-wrap">
        <Tabs {tabs} active={activeTab} onChange={setTab} />
      </div>

      <div class="tab-body">
        {#if activeTab === 'overview'}
          <OverviewTab {instance} />
        {:else if activeTab === 'mods'}
          <ModsTab {instance} />
        {:else if activeTab === 'resourcepacks'}
          <FilesTab instanceId={instance.id} folder="resourcepacks" mode="packs" />
        {:else if activeTab === 'worlds'}
          <FilesTab instanceId={instance.id} folder="saves" mode="worlds" />
        {:else if activeTab === 'screenshots'}
          <FilesTab instanceId={instance.id} folder="screenshots" mode="screenshots" />
        {:else if activeTab === 'logs'}
          <LogsTab instanceId={instance.id} />
        {:else if activeTab === 'settings'}
          <SettingsTab {instance} onDeleted={askDelete} onDuplicate={duplicate} onExport={doExport} onOpenFolder={openFolder} />
        {/if}
      </div>
    </div>
  </div>
{/if}

<Modal bind:open={deleteOpen} title={fmt(t.instance.settings.deleteTitle, { name: instance?.name ?? '' })} size="sm">
  {#snippet children()}
    <p class="text-2 delete-text">{t.instance.settings.deleteText}</p>
    {#if isBedrock}
      <p class="text-2 delete-text">{t.instance.settings.deleteBedrockText}</p>
    {/if}
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={() => (deleteOpen = false)}>{t.common.cancel}</button>
    <button type="button" class="btn btn-danger" disabled={deleting} onclick={confirmDelete}>
      <Trash2 size={15} /> {deleting ? t.common.loading : t.common.delete}
    </button>
  {/snippet}
</Modal>

<style>
  .not-found-wrap {
    padding-top: 40px;
  }
  .nf-card {
    display: grid;
    place-items: center;
    padding: 60px;
    color: var(--accent-2);
  }
  .inst-hero {
    position: relative;
    border-radius: var(--radius-xl);
    padding: 14px 22px 20px;
    overflow: hidden;
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow:
      0 26px 60px -30px color-mix(in srgb, var(--hero-accent) 70%, transparent),
      inset 0 1px 0 rgba(255, 255, 255, 0.16);
  }
  .hero-grid {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(rgba(255, 255, 255, 0.06) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.06) 1px, transparent 1px);
    background-size: 32px 32px;
    mask-image: radial-gradient(600px 240px at 25% 40%, rgba(0, 0, 0, 0.9), transparent 75%);
    -webkit-mask-image: radial-gradient(600px 240px at 25% 40%, rgba(0, 0, 0, 0.9), transparent 75%);
    pointer-events: none;
  }
  .hero-top {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 10px;
  }
  .back-link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.86);
    padding: 5px 10px 5px 8px;
    border-radius: 999px;
    background: rgba(6, 10, 23, 0.3);
    border: 1px solid rgba(255, 255, 255, 0.14);
    text-decoration: none;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-spring);
  }
  .back-link:hover {
    background: rgba(6, 10, 23, 0.5);
    text-decoration: none;
    transform: translateX(-2px);
  }
  .hero-tools {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tool-chip {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    color: rgba(255, 255, 255, 0.9);
    background: rgba(6, 10, 23, 0.3);
    border: 1px solid rgba(255, 255, 255, 0.14);
    backdrop-filter: blur(8px);
    transition:
      background-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-spring),
      color var(--dur-fast) var(--ease-out);
  }
  .tool-chip:hover:not(:disabled) {
    background: rgba(6, 10, 23, 0.55);
    transform: translateY(-1px);
  }
  .tool-chip:disabled {
    opacity: 0.6;
    cursor: progress;
  }
  .tool-chip.faved {
    color: var(--gold);
  }
  .tool-chip.danger:hover {
    background: color-mix(in srgb, var(--danger) 75%, transparent);
    color: #fff;
  }
  .hero-main {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .inst-glyph {
    width: 68px;
    height: 68px;
    flex: none;
    display: grid;
    place-items: center;
    font-size: 36px;
    border-radius: 20px;
    background: rgba(6, 10, 23, 0.28);
    border: 1px solid rgba(255, 255, 255, 0.18);
    backdrop-filter: blur(8px);
    box-shadow: 0 16px 34px -16px rgba(0, 0, 0, 0.6);
    transform: rotate(-3deg);
  }
  .inst-titles {
    flex: 1;
    min-width: 0;
  }
  .inst-titles h1 {
    font-size: clamp(22px, 2.6vw, 30px);
    font-weight: 700;
    color: #fff;
    letter-spacing: -0.025em;
    text-shadow: 0 2px 18px rgba(0, 0, 0, 0.35);
    overflow-wrap: anywhere;
    line-height: 1.12;
  }
  .inst-badges {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 9px;
  }
  .glass-badge {
    padding: 3px 10px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.15);
    border: 1px solid rgba(255, 255, 255, 0.18);
    color: rgba(255, 255, 255, 0.92);
    font-size: 11.5px;
    font-weight: 600;
    backdrop-filter: blur(6px);
  }
  .hero-cta {
    flex: none;
    margin-left: auto;
  }
  .install-strip {
    margin-top: 14px;
    padding: 12px 16px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid color-mix(in srgb, var(--accent) 35%, transparent);
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .install-row {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    color: var(--text-2);
    flex-wrap: wrap;
  }
  .install-label {
    font-weight: 600;
    color: var(--text);
  }
  .install-pct {
    margin-left: auto;
    font-weight: 700;
    color: var(--accent-2);
    font-variant-numeric: tabular-nums;
  }
  .mono {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .tabs-wrap {
    margin-top: 18px;
  }
  .tab-body {
    padding-top: 22px;
    padding-bottom: 20px;
  }
  .delete-text {
    line-height: 1.6;
  }
  @media (max-width: 760px) {
    .hero-main {
      flex-wrap: wrap;
    }
    .hero-cta {
      margin-left: 0;
      width: 100%;
    }
  }
</style>
