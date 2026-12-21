<script lang="ts">
  import {
    Download,
    Users,
    Calendar,
    ExternalLink,
    Scale,
    ChevronDown,
    ChevronUp,
    PackagePlus,
    AlertTriangle,
    Layers,
    RefreshCw,
  } from 'lucide-svelte';
  import Drawer from '../components/Drawer.svelte';
  import Markdown from '../components/Markdown.svelte';
  import { t, fmt } from '../i18n';
  import {
    errorMessage,
    formatCount,
    formatDate,
    itemIconGradient,
    loaderLabel,
  } from '../format';
  import { getProject, getVersions } from '../api/modrinth';
  import { openExternal } from '../api/instances';
  import type { Instance, ModrinthProject, ModrinthVersion } from '../api/types';

  let {
    projectId,
    targetInstance,
    compatible,
    busyKey,
    onClose,
    onInstall,
  }: {
    projectId: string | null;
    targetInstance: Instance | null;
    compatible: boolean;
    busyKey: string | null;
    onClose: () => void;
    onInstall: (opts: { projectId: string; title: string; projectType: string; versionId?: string }) => void;
  } = $props();

  let project = $state<ModrinthProject | null>(null);
  let versions = $state<ModrinthVersion[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let showAllVersions = $state(false);
  let loadedKey = $state<string | null>(null);

  $effect(() => {
    const id = projectId;
    const inst = targetInstance;
    if (!id) return;
    const key = `${id}|${inst?.loader ?? ''}|${inst?.mcVersion ?? ''}`;
    if (loadedKey !== key) void load(id, inst);
  });

  async function load(id: string, inst: Instance | null) {
    loading = true;
    error = null;
    loadedKey = `${id}|${inst?.loader ?? ''}|${inst?.mcVersion ?? ''}`;
    showAllVersions = false;
    try {
      project = await getProject(id);
      const usesLoader = project.projectType === 'mod';
      const loaders = inst && inst.loader !== 'vanilla' ? [inst.loader] : [];
      versions = await getVersions(
        id,
        usesLoader && loaders.length > 0 ? loaders[0] : null,
        inst ? inst.mcVersion : null
      );
      if (versions.length === 0 && inst) {
        versions = await getVersions(id, null, null);
      }
    } catch (e) {
      error = errorMessage(e);
      project = null;
      versions = [];
    } finally {
      loading = false;
    }
  }

  const typeLabel = $derived.by(() => {
    switch (project?.projectType) {
      case 'modpack':
        return t.discover.typeModpack;
      case 'resourcepack':
        return t.discover.typeResourcepack;
      case 'shader':
        return t.discover.typeShader;
      default:
        return t.discover.typeMod;
    }
  });

  const canInstallHere = $derived(
    !!project && (project.projectType === 'modpack' || (!!targetInstance && compatible))
  );

  const visibleVersions = $derived(showAllVersions ? versions : versions.slice(0, 8));

  async function openLink(url: string | null | undefined) {
    if (!url || !/^https?:\/\//i.test(url)) return;
    await openExternal(url).catch(() => {});
  }

  function install(versionId?: string) {
    if (!project) return;
    onInstall({
      projectId: project.id,
      title: project.title,
      projectType: project.projectType,
      versionId,
    });
  }

  function isBusy(versionId?: string): boolean {
    if (!project || !busyKey) return false;
    return busyKey === project.id || busyKey === `${project.id}:${versionId ?? 'latest'}`;
  }
</script>

<Drawer open={projectId !== null} title={project?.title ?? t.common.loading} width={560} {onClose}>
  {#snippet children()}
    {#if loading && !project}
      <div class="pd-skeleton">
        <div class="skeleton" style="height:84px"></div>
        <div class="skeleton" style="height:160px"></div>
        <div class="skeleton" style="height:220px"></div>
      </div>
    {:else if error}
      <div class="pd-error">
        <AlertTriangle size={26} />
        <h3>{t.discover.errorTitle}</h3>
        <p class="muted">{error}</p>
        <button type="button" class="btn btn-secondary" onclick={() => projectId && load(projectId, targetInstance)}>
          <RefreshCw size={14} /> {t.common.retry}
        </button>
      </div>
    {:else if project}
      <div class="pd-head">
        {#if project.iconUrl}
          <img class="pd-icon" src={project.iconUrl} alt="" loading="lazy" />
        {:else}
          <span class="pd-icon pd-icon-letter" style="background: {itemIconGradient(project.slug, project.color)}">
            {project.title.charAt(0).toUpperCase()}
          </span>
        {/if}
        <div class="pd-titles">
          <div class="pd-badges">
            <span class="badge badge-accent">{typeLabel}</span>
            {#if project.license}<span class="badge badge-gold">{project.license.name}</span>{/if}
          </div>
          <h2>{project.title}</h2>
          <p class="muted pd-author">by {project.slug} · {project.categories.slice(0, 3).join(', ')}</p>
        </div>
      </div>

      <p class="pd-desc">{project.description}</p>

      <div class="pd-stats">
        <span><Download size={14} /> {fmt(t.discover.downloads, { n: formatCount(project.downloads) })}</span>
        <span><Users size={14} /> {fmt(t.discover.followers, { n: formatCount(project.followers) })}</span>
        {#if project.updated}
          <span><Calendar size={14} /> {fmt(t.discover.updated, { when: formatDate(project.updated) })}</span>
        {/if}
      </div>

      {#if project.projectType === 'modpack'}
        <div class="pd-install-box">
          <div class="pd-target">
            <Layers size={16} />
            <div>
              <p class="pd-target-name">{t.discover.modpackInstalling.replace('{name}', project.title)}</p>
              <p class="muted pd-target-sub">{t.discover.dependencyNote}</p>
            </div>
          </div>
          <button type="button" class="btn btn-primary" onclick={() => install()} disabled={isBusy()}>
            <PackagePlus size={16} /> {isBusy() ? t.discover.installing : t.discover.install}
          </button>
        </div>
      {:else if targetInstance && compatible}
        <div class="pd-install-box">
          <div class="pd-target">
            <span class="pd-target-glyph">{targetInstance.icon ?? '◆'}</span>
            <div>
              <p class="pd-target-name">{fmt(t.discover.installTo, { instance: targetInstance.name })}</p>
              <p class="muted pd-target-sub">
                {loaderLabel(targetInstance.loader)} · {targetInstance.mcVersion} · {t.discover.dependencyNote}
              </p>
            </div>
          </div>
          <button type="button" class="btn btn-primary" onclick={() => install()} disabled={isBusy()}>
            <PackagePlus size={16} /> {isBusy() ? t.discover.installing : t.discover.install}
          </button>
        </div>
      {:else if targetInstance && !compatible}
        <div class="pd-warn">
          <AlertTriangle size={16} />
          <p>{t.discover.instancePickerIncompatible}</p>
        </div>
      {:else}
        <div class="pd-warn info">
          <AlertTriangle size={16} />
          <p>{t.discover.chooseInstance}</p>
        </div>
      {/if}

      {#if project.gallery.length > 0}
        <section class="pd-section">
          <h3>{t.discover.gallery}</h3>
          <div class="pd-gallery no-scrollbar">
            {#each project.gallery as img}
              <img src={img.url} alt={img.title ?? ''} loading="lazy" />
            {/each}
          </div>
        </section>
      {/if}

      <section class="pd-section pd-links">
        {#if project.sourceUrl}
          <button type="button" class="chip" onclick={() => openLink(project?.sourceUrl)}>
            <ExternalLink size={13} /> {t.discover.source}
          </button>
        {/if}
        {#if project.issuesUrl}
          <button type="button" class="chip" onclick={() => openLink(project?.issuesUrl)}>
            <ExternalLink size={13} /> {t.discover.issues}
          </button>
        {/if}
        {#if project.wikiUrl}
          <button type="button" class="chip" onclick={() => openLink(project?.wikiUrl)}>
            <ExternalLink size={13} /> {t.discover.wiki}
          </button>
        {/if}
        {#if project.discordUrl}
          <button type="button" class="chip" onclick={() => openLink(project?.discordUrl)}>
            <ExternalLink size={13} /> {t.discover.discord}
          </button>
        {/if}
        {#if project.license?.url}
          <button type="button" class="chip" onclick={() => openLink(project?.license?.url)}>
            <Scale size={13} /> {project.license.name}
          </button>
        {/if}
      </section>

      <section class="pd-section">
        <h3>{t.discover.description}</h3>
        <Markdown source={project.body} />
      </section>

      <section class="pd-section">
        <h3>{t.discover.versions}</h3>
        {#if versions.length === 0}
          <p class="muted pd-empty">{t.discover.noVersions}</p>
        {:else}
          <ul class="pd-versions">
            {#each visibleVersions as v (v.id)}
              <li>
                <div class="pv-main">
                  <div class="pv-title-line">
                    <span class="pv-name">{v.name || v.versionNumber}</span>
                    <span class="badge" class:badge-accent={v.versionType === 'release'} class:badge-gold={v.versionType === 'beta'} class:badge-danger={v.versionType === 'alpha'}>
                      {v.versionType}
                    </span>
                  </div>
                  <p class="muted pv-meta">
                    {v.gameVersions.slice(0, 4).join(', ')}{v.gameVersions.length > 4 ? '…' : ''} · {v.loaders.join(', ')}
                    {#if v.datePublished}· {formatDate(v.datePublished)}{/if}
                  </p>
                </div>
                <button
                  type="button"
                  class="btn btn-secondary btn-sm"
                  onclick={() => install(v.id)}
                  disabled={!canInstallHere || busyKey !== null}
                  title={!targetInstance ? t.discover.chooseInstance : !compatible ? t.discover.instancePickerIncompatible : t.discover.versionInstall}
                >
                  {isBusy(v.id) ? t.discover.installing : t.discover.versionInstall}
                </button>
              </li>
            {/each}
          </ul>
          {#if versions.length > 8}
            <button type="button" class="btn btn-ghost btn-sm pd-more" onclick={() => (showAllVersions = !showAllVersions)}>
              {#if showAllVersions}<ChevronUp size={14} /> {t.common.clear}{:else}<ChevronDown size={14} /> {t.discover.showAllVersions} ({versions.length}){/if}
            </button>
          {/if}
        {/if}
      </section>
    {/if}
  {/snippet}
</Drawer>

<style>
  .pd-skeleton {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .pd-error {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    text-align: center;
    padding: 48px 20px;
    color: var(--warning);
  }
  .pd-head {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .pd-icon {
    width: 64px;
    height: 64px;
    flex: none;
    border-radius: 16px;
    object-fit: cover;
    box-shadow:
      inset 0 0 0 1px rgba(255, 255, 255, 0.14),
      0 10px 24px -12px rgba(0, 0, 0, 0.5);
  }
  .pd-icon-letter {
    display: grid;
    place-items: center;
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 28px;
    color: #fff;
  }
  .pd-titles {
    min-width: 0;
  }
  .pd-titles h2 {
    font-size: 21px;
    margin-top: 4px;
    overflow-wrap: anywhere;
  }
  .pd-badges {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .pd-author {
    font-size: 12.5px;
    margin-top: 3px;
  }
  .pd-desc {
    margin-top: 14px;
    font-size: 13.5px;
    color: var(--text-2);
    line-height: 1.55;
  }
  .pd-stats {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 16px;
    margin-top: 12px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .pd-stats span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .pd-stats :global(svg) {
    color: var(--accent-2);
  }
  .pd-install-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-top: 16px;
    padding: 12px 14px;
    border-radius: var(--radius-md);
    background: linear-gradient(180deg, var(--accent-softer), transparent), var(--surface-1);
    border: 1px solid color-mix(in srgb, var(--accent) 32%, transparent);
    flex-wrap: wrap;
  }
  .pd-target {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .pd-target :global(svg) {
    color: var(--accent-2);
    flex: none;
  }
  .pd-target-glyph {
    width: 34px;
    height: 34px;
    flex: none;
    border-radius: 10px;
    display: grid;
    place-items: center;
    font-size: 17px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .pd-target-name {
    font-weight: 600;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .pd-target-sub {
    font-size: 11.5px;
    margin-top: 2px;
    line-height: 1.4;
  }
  .pd-warn {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    margin-top: 16px;
    padding: 11px 13px;
    border-radius: var(--radius-md);
    background: var(--warning-soft);
    color: var(--warning);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .pd-warn.info {
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .pd-warn :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .pd-section {
    margin-top: 22px;
  }
  .pd-section h3 {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-muted);
    margin-bottom: 10px;
  }
  .pd-gallery {
    display: flex;
    gap: 10px;
    overflow-x: auto;
    padding-bottom: 6px;
  }
  .pd-gallery img {
    height: 150px;
    border-radius: var(--radius-md);
    object-fit: cover;
    flex: none;
    border: 1px solid var(--border);
  }
  .pd-links {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pd-empty {
    font-size: 12.5px;
  }
  .pd-versions {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .pd-versions li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-sm);
    background: var(--surface-1);
    border: 1px solid var(--border);
  }
  .pv-main {
    min-width: 0;
  }
  .pv-title-line {
    display: flex;
    align-items: center;
    gap: 7px;
    flex-wrap: wrap;
  }
  .pv-name {
    font-weight: 600;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .pv-meta {
    font-size: 11.5px;
    margin-top: 3px;
    line-height: 1.45;
  }
  .pd-more {
    margin-top: 8px;
  }
</style>
