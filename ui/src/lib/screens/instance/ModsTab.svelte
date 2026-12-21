<script lang="ts">
  import {
    Package,
    Plus,
    RefreshCw,
    FolderOpen,
    Trash2,
    Search,
    Download,
    ArrowUpCircle,
    Sparkles,
    Box,
  } from 'lucide-svelte';
  import type { Instance, InstalledMod, ModUpdate } from '../../api/types';
  import { app } from '../../stores/app.svelte';
  import { router } from '../../stores/router.svelte';
  import { t, fmt } from '../../i18n';
  import { errorDetails, errorMessage, initials } from '../../format';
  import { toasts } from '../../stores/toasts.svelte';
  import EmptyState from '../../components/EmptyState.svelte';
  import Switch from '../../components/Switch.svelte';
  import Modal from '../../components/Modal.svelte';
  import {
    checkModUpdates,
    installMod,
    listMods,
    openInstanceFolder,
    removeMod,
    setModEnabled,
  } from '../../api/instances';

  let { instance }: { instance: Instance } = $props();

  let mods = $state<InstalledMod[]>([]);
  let loading = $state(true);
  let filter = $state('');
  let updatingFile = $state<string | null>(null);
  let checking = $state(false);
  let updates = $state<ModUpdate[]>([]);
  let updatingAll = $state(false);
  let removeTarget = $state<InstalledMod | null>(null);
  let removeOpen = $state(false);
  let removing = $state(false);

  const isModded = $derived(instance.loader !== 'vanilla');

  async function load() {
    if (!instance || instance.loader === 'vanilla') {
      mods = [];
      loading = false;
      return;
    }
    try {
      mods = await listMods(instance.id);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const iid = instance.id;
    const rev = app.revisions.mods;
    if (rev < 0 || !iid) return;
    loading = true;
    void load();
  });

  // Clear stale updates when switching instances.
  let lastInstance = $state('');
  $effect(() => {
    if (lastInstance !== instance.id) {
      lastInstance = instance.id;
      updates = [];
      filter = '';
    }
  });

  const visible = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    const list = [...mods].sort((a, b) => {
      if (a.enabled !== b.enabled) return a.enabled ? -1 : 1;
      return a.name.localeCompare(b.name);
    });
    if (!q) return list;
    return list.filter((m) =>
      [m.name, m.filename, m.versionNumber ?? '', m.source].join(' ').toLowerCase().includes(q)
    );
  });

  async function toggleMod(mod: InstalledMod, enabled: boolean) {
    try {
      const updated = await setModEnabled(instance.id, mod.filename, enabled);
      const idx = mods.findIndex((m) => m.filename === mod.filename);
      if (idx >= 0) mods[idx] = updated;
      else void load();
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
      void load();
    }
  }

  function askRemove(mod: InstalledMod) {
    removeTarget = mod;
    removeOpen = true;
  }

  async function confirmRemove() {
    if (!removeTarget) return;
    removing = true;
    try {
      await removeMod(instance.id, removeTarget.filename);
      mods = mods.filter((m) => m.filename !== removeTarget?.filename);
      removeOpen = false;
      removeTarget = null;
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      removing = false;
    }
  }

  async function checkUpdates() {
    if (checking) return;
    checking = true;
    try {
      updates = await checkModUpdates(instance.id);
      if (updates.length === 0) toasts.info(t.instance.mods.noUpdates);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      checking = false;
    }
  }

  async function applyUpdate(u: ModUpdate): Promise<number> {
    const res = await installMod(instance.id, u.projectId, u.latestVersionId);
    updates = updates.filter((x) => x.filename !== u.filename);
    return res.installed.length;
  }

  async function updateOne(u: ModUpdate) {
    updatingFile = u.filename;
    try {
      await applyUpdate(u);
      toasts.success(fmt(t.instance.mods.updated, { name: u.name }));
      await load();
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      updatingFile = null;
    }
  }

  async function updateAll() {
    if (updatingAll) return;
    updatingAll = true;
    let count = 0;
    try {
      for (const u of [...updates]) {
        updatingFile = u.filename;
        count += await applyUpdate(u);
      }
      if (count > 0) toasts.success(fmt(t.toasts.modsUpdated, { n: count }));
      await load();
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      updatingAll = false;
      updatingFile = null;
    }
  }

  async function openFolder() {
    try {
      await openInstanceFolder(instance.id);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e));
    }
  }

  function browseMods() {
    router.navigate({ name: 'discover', instanceId: instance.id, type: 'mod' });
  }
</script>

{#if !isModded}
  <EmptyState icon={Box} title={t.instance.mods.emptyVanilla} text={t.instance.mods.emptyVanillaText}>
    <button type="button" class="btn btn-primary" onclick={() => router.navigate({ name: 'create' })}>
      <Plus size={16} /> {t.nav.newInstance}
    </button>
  </EmptyState>
{:else}
  <div class="mods-head">
    <div class="mods-title">
      <h2>{t.instance.mods.title}</h2>
      <span class="badge">{mods.length}</span>
    </div>
    <div class="mods-actions">
      <button type="button" class="btn btn-secondary" onclick={openFolder} title={t.instance.mods.openFolder}>
        <FolderOpen size={15} /> <span class="hide-sm">{t.instance.mods.openFolder}</span>
      </button>
      <button type="button" class="btn btn-secondary" onclick={checkUpdates} disabled={checking || mods.length === 0}>
        <RefreshCw size={15} class={checking ? 'spin' : ''} />
        {checking ? t.instance.mods.checking : t.instance.mods.checkUpdates}
      </button>
      <button type="button" class="btn btn-primary" onclick={browseMods}>
        <Plus size={16} /> {t.instance.mods.add}
      </button>
    </div>
  </div>

  {#if updates.length > 0}
    <div class="updates-panel">
      <div class="updates-head">
        <span class="updates-title">
          <ArrowUpCircle size={16} /> {fmt(t.instance.mods.updatesFound, { n: updates.length })}
        </span>
        <button type="button" class="btn btn-gold btn-sm" onclick={updateAll} disabled={updatingAll}>
          <Download size={14} /> {updatingAll ? t.instance.mods.updating.replace('{name}', '…') : t.instance.mods.updateAll}
        </button>
      </div>
      <ul class="updates-list">
        {#each updates as u (u.filename)}
          <li class="stagger-item" style="--i:0">
            <span class="update-name">{u.name}</span>
            <span class="muted update-ver">{u.latestVersionNumber}</span>
            <button
              type="button"
              class="btn btn-secondary btn-sm"
              onclick={() => updateOne(u)}
              disabled={updatingAll || updatingFile !== null}
            >
              {updatingFile === u.filename ? t.common.installing : t.common.update}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if loading}
    <div class="mod-skeletons">
      {#each [0, 1, 2, 3] as i (i)}
        <div class="skeleton mod-skeleton" style="height:62px"></div>
      {/each}
    </div>
  {:else if mods.length === 0}
    <EmptyState icon={Package} title={t.instance.mods.empty} text={t.instance.mods.emptyText}>
      <button type="button" class="btn btn-primary" onclick={browseMods}>
        <Sparkles size={16} /> {t.instance.mods.toDiscover}
      </button>
      <button type="button" class="btn btn-secondary" onclick={openFolder}>
        <FolderOpen size={15} /> {t.instance.mods.openFolder}
      </button>
    </EmptyState>
  {:else}
    <div class="mods-toolbar">
      <div class="mods-search">
        <Search size={15} aria-hidden="true" />
        <input
          class="input"
          type="search"
          placeholder={t.instance.mods.searchPlaceholder}
          bind:value={filter}
          aria-label={t.instance.mods.searchPlaceholder}
        />
      </div>
      <span class="muted mods-count">
        {mods.filter((m) => m.enabled).length} / {mods.length} {t.common.enabled.toLowerCase()}
      </span>
    </div>
    <ul class="mod-list">
      {#each visible as mod, i (mod.filename)}
        <li class="mod-row stagger-item" class:disabled={!mod.enabled} style="--i:{i}">
          <span
            class="mod-art"
            style="background: linear-gradient(140deg, hsl({(mod.name.length * 47) % 360} 58% 52%), hsl({(mod.name.length * 47 + 40) % 360} 55% 32%))"
            aria-hidden="true"
          >
            {initials(mod.name)}
          </span>
          <div class="mod-copy">
            <div class="mod-name-line">
              <span class="mod-name">{mod.name}</span>
              {#if mod.versionNumber}<span class="badge badge-accent">{mod.versionNumber}</span>{/if}
              {#if mod.source === 'modrinth'}
                <span class="badge badge-success">{t.instance.mods.sourceModrinth}</span>
              {:else}
                <span class="badge">{t.instance.mods.sourceManual}</span>
              {/if}
            </div>
            <p class="mod-file mono" title={mod.filename}>{mod.filename}</p>
          </div>
          <div class="mod-actions">
            <Switch
              checked={mod.enabled}
              onChange={(value) => toggleMod(mod, value)}
              label={mod.enabled ? t.instance.mods.disable : t.instance.mods.enable}
            />
            <button
              type="button"
              class="btn btn-ghost btn-icon btn-sm remove-btn"
              onclick={() => askRemove(mod)}
              aria-label="{t.instance.mods.remove}: {mod.name}"
              title={t.instance.mods.remove}
            >
              <Trash2 size={15} />
            </button>
          </div>
        </li>
      {/each}
    </ul>
    {#if visible.length === 0}
      <p class="muted no-match">{t.library.noResults}</p>
    {/if}
    <p class="muted mods-foot">
      {mods.length} {t.instance.tabs.mods.toLowerCase()} — {t.discover.dependencyNote}
    </p>
  {/if}
{/if}

<Modal
  bind:open={removeOpen}
  title={removeTarget ? fmt(t.instance.mods.removeConfirm, { name: removeTarget.name }) : ''}
  size="sm"
>
  {#snippet children()}
    <p class="text-2">{t.instance.mods.removeConfirmText}</p>
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={() => (removeOpen = false)}>{t.common.cancel}</button>
    <button type="button" class="btn btn-danger" onclick={confirmRemove} disabled={removing}>
      <Trash2 size={15} /> {removing ? t.common.loading : t.instance.mods.remove}
    </button>
  {/snippet}
</Modal>

<style>
  .mods-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    flex-wrap: wrap;
    margin-bottom: 16px;
  }
  .mods-title {
    display: flex;
    align-items: center;
    gap: 9px;
  }
  .mods-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .updates-panel {
    margin-bottom: 16px;
    padding: 14px 16px;
    border-radius: var(--radius-md);
    background: linear-gradient(180deg, var(--gold-soft), transparent), var(--surface-1);
    border: 1px solid color-mix(in srgb, var(--gold) 35%, transparent);
  }
  .updates-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 10px;
  }
  .updates-title {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-weight: 600;
    font-size: 13.5px;
    color: var(--gold-2);
  }
  .updates-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .updates-list li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 10px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
  }
  .update-name {
    font-weight: 600;
    font-size: 13px;
  }
  .update-ver {
    font-size: 12px;
    flex: 1;
  }
  .mods-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 12px;
    flex-wrap: wrap;
  }
  .mods-search {
    position: relative;
    flex: 1 1 220px;
    max-width: 300px;
    display: flex;
    align-items: center;
  }
  .mods-search > :global(svg) {
    position: absolute;
    left: 11px;
    color: var(--text-muted);
    pointer-events: none;
  }
  .mods-search .input {
    padding-left: 34px;
    height: 34px;
  }
  .mods-count {
    font-size: 12px;
  }
  .mod-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .mod-row {
    display: flex;
    align-items: center;
    gap: 13px;
    padding: 11px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      opacity var(--dur-base) var(--ease-out),
      transform var(--dur-base) var(--ease-spring);
  }
  .mod-row:hover {
    border-color: var(--border-strong);
    transform: translate3d(0, -1px, 0);
  }
  .mod-row.disabled {
    opacity: 0.58;
  }
  .mod-art {
    width: 40px;
    height: 40px;
    flex: none;
    border-radius: 12px;
    display: grid;
    place-items: center;
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 14px;
    color: #fff;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.16);
  }
  .mod-copy {
    flex: 1;
    min-width: 0;
  }
  .mod-name-line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 7px;
  }
  .mod-name {
    font-weight: 600;
    font-size: 13.5px;
  }
  .mod-file {
    margin-top: 3px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mono {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
  }
  .mod-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }
  .remove-btn:hover {
    color: var(--danger);
    background: var(--danger-soft);
  }
  .no-match {
    text-align: center;
    padding: 18px;
    font-size: 13px;
  }
  .mods-foot {
    margin-top: 14px;
    font-size: 12px;
  }
  .mod-skeletons {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  @media (max-width: 700px) {
    .hide-sm {
      display: none;
    }
  }
</style>
