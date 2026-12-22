<script lang="ts">
  import {
    Save,
    Trash2,
    Copy,
    Download,
    FolderOpen,
    Star,
    Tag,
    X,
    Plus,
    Monitor,
    Cpu,
    Info,
    Loader2,
    RotateCcw,
    Sparkles,
  } from 'lucide-svelte';
  import type { Instance } from '../../api/types';
  import { app } from '../../stores/app.svelte';
  import { t } from '../../i18n';
  import { ACCENT_SWATCHES, errorMessage, loaderLabel } from '../../format';
  import { toasts } from '../../stores/toasts.svelte';
  import Switch from '../../components/Switch.svelte';
  import { listLoaderVersions } from '../../api/system';
  import type { LoaderVersionInfo } from '../../api/types';

  let {
    instance,
    onDeleted,
    onDuplicate,
    onExport,
    onOpenFolder,
  }: {
    instance: Instance;
    onDeleted: () => void;
    onDuplicate: () => void;
    onExport: () => void;
    onOpenFolder: () => void;
  } = $props();

  const ICONS = ['🌿', '⚗️', '⚙️', '🧪', '⚡', '📼', '🧊', '📦', '🏕️', '🌌', '🗺️', '🔥', '💎', '🐉', '🛠️', '🎯'];

  // svelte-ignore state_referenced_locally
  let form = $state<Instance>({ ...instance });
  let jvmText = $state('');
  let customJava = $state('');
  let javaChoice = $state('auto');
  let resolutionOn = $state(false);
  let saving = $state(false);
  let loaderVersions = $state<LoaderVersionInfo[]>([]);
  let loaderVersionsLoading = $state(false);
  let loaderVersionsError = $state<string | null>(null);
  let tagInput = $state('');

  // Sync the form whenever the instance record is replaced.
  $effect(() => {
    const cur = instance;
    form = { ...cur };
    jvmText = cur.jvmArgs.join(' ');
    resolutionOn = cur.resolution != null;
    if (!cur.javaPath) {
      javaChoice = 'auto';
      customJava = '';
    } else if (app.java.some((j) => j.path === cur.javaPath)) {
      javaChoice = cur.javaPath;
      customJava = '';
    } else {
      javaChoice = 'custom';
      customJava = cur.javaPath;
    }
  });

  $effect(() => {
    const loader = instance.loader;
    const mc = instance.mcVersion;
    if (loader === 'vanilla') {
      loaderVersions = [];
      loaderVersionsError = null;
      return;
    }
    loaderVersionsLoading = true;
    loaderVersionsError = null;
    void listLoaderVersions(loader, mc)
      .then((list) => {
        loaderVersions = list;
      })
      .catch((e) => {
        loaderVersions = [];
        loaderVersionsError = errorMessage(e);
      })
      .finally(() => {
        loaderVersionsLoading = false;
      });
  });

  const groups = $derived(
    Array.from(new Set(app.instances.map((i) => i.group).filter((g): g is string => !!g))).sort()
  );

  function normalized(inst: Instance): Instance {
    return {
      ...inst,
      name: inst.name.trim() || inst.name,
      group: inst.group?.trim() ? inst.group.trim() : null,
      minMemoryMb: inst.minMemoryMb && inst.minMemoryMb > 0 ? inst.minMemoryMb : null,
    };
  }

  const parsedArgs = $derived(
    jvmText
      .split(/[\n\r]+|\s+/)
      .map((s) => s.trim())
      .filter(Boolean)
  );

  const candidate = $derived<Instance>({
    ...form,
    name: form.name.trim() || instance.name,
    group: form.group?.trim() ? form.group.trim() : null,
    jvmArgs: parsedArgs,
    minMemoryMb: form.minMemoryMb && form.minMemoryMb > 0 ? form.minMemoryMb : null,
    resolution: resolutionOn
      ? {
          width: Math.min(7680, Math.max(320, Math.round(form.resolution?.width ?? 1280))),
          height: Math.min(4320, Math.max(240, Math.round(form.resolution?.height ?? 720))),
        }
      : null,
  });

  const dirty = $derived(JSON.stringify(normalized(candidate)) !== JSON.stringify(normalized(instance)));
  const loaderChanged = $derived(instance.loader !== 'vanilla' && form.loaderVersion !== instance.loaderVersion);
  const javaPathDirty = $derived((form.javaPath ?? null) !== (instance.javaPath ?? null));

  function onLoaderVersionChange(value: string) {
    form.loaderVersion = value || null;
  }

  function onJavaChoice(value: string) {
    javaChoice = value;
    if (value === 'auto') {
      form.javaPath = null;
    } else if (value === 'custom') {
      form.javaPath = customJava.trim() || null;
    } else {
      form.javaPath = value;
    }
  }

  function onCustomJava(value: string) {
    customJava = value;
    form.javaPath = value.trim() || null;
  }

  function toggleResolution() {
    resolutionOn = !resolutionOn;
    if (resolutionOn && !form.resolution) form.resolution = { width: 1280, height: 720 };
  }

  function setPreset(preset: string) {
    form.jvmPreset = preset;
  }

  async function addTag() {
    const value = tagInput.trim().toLowerCase();
    if (!value) return;
    tagInput = '';
    if (!form.tags.includes(value)) form.tags = [...form.tags, value];
  }

  function removeTag(tag: string) {
    form.tags = form.tags.filter((x) => x !== tag);
  }

  function discard() {
    form = { ...instance };
    jvmText = instance.jvmArgs.join(' ');
    resolutionOn = instance.resolution != null;
    customJava = '';
    javaChoice = 'auto';
    javaChoice = !instance.javaPath
      ? 'auto'
      : app.java.some((j) => j.path === instance.javaPath)
        ? instance.javaPath
        : 'custom';
    if (javaChoice === 'custom') customJava = instance.javaPath ?? '';
  }

  async function save() {
    if (saving || !dirty) return;
    saving = true;
    const next: Instance = { ...candidate };
    if (loaderChanged) next.resolvedVersionId = null;
    const needsReinstall = loaderChanged;
    const saved = await app.saveInstance(next);
    saving = false;
    if (saved) {
      toasts.success(t.toasts.instanceUpdated);
      if (needsReinstall) await app.install(saved.id);
    }
  }

  const isHorizon = $derived(instance.edition === 'horizon');
  const isBedrock = $derived(instance.edition === 'bedrock');
  const horizonInfo = $derived(app.editions.find((e) => e.id === 'horizon') ?? null);
  const bedrockInfo = $derived(app.editions.find((e) => e.id === 'bedrock') ?? null);
  const memGb = $derived((form.memoryMb / 1024).toFixed(1));
  const presetLabels: Record<string, string> = {
    balanced: t.instance.settings.presetBalanced,
    'low-memory': t.instance.settings.presetLowMemory,
    performance: t.instance.settings.presetPerformance,
  };
</script>

<div class="settings-tab">
  <div class="st-col">
    <!-- Identity -->
    <section class="card st-card">
      <h3 class="st-title"><Info size={15} /> {t.instance.settings.identity}</h3>
      <div class="field">
        <label class="field-label" for="inst-name">{t.instance.settings.name}</label>
        <input id="inst-name" class="input" type="text" maxlength="64" bind:value={form.name} />
      </div>
      <div class="field">
        <span class="field-label">{t.instance.settings.icon}</span>
        <div class="icon-grid">
          <button
            type="button"
            class="icon-option"
            class:selected={form.icon == null}
            onclick={() => (form.icon = null)}
            title="◆"
            aria-label="{t.instance.settings.accentAuto} — ◆"
          >◆</button>
          {#each ICONS as icon}
            <button
              type="button"
              class="icon-option"
              class:selected={form.icon === icon}
              aria-pressed={form.icon === icon}
              aria-label={icon}
              onclick={() => (form.icon = icon)}
            >{icon}</button>
          {/each}
        </div>
      </div>
      <div class="field">
        <span class="field-label">{t.instance.settings.accent}</span>
        <div class="swatches">
          <button
            type="button"
            class="swatch swatch-auto"
            class:selected={form.accent == null}
            onclick={() => (form.accent = null)}
            aria-label={t.instance.settings.accentAuto}
            aria-pressed={form.accent == null}
            title={t.instance.settings.accentAuto}
          ><RotateCcw size={13} /></button>
          {#each ACCENT_SWATCHES as color}
            <button
              type="button"
              class="swatch"
              class:selected={form.accent === color}
              style="background: {color}"
              onclick={() => (form.accent = color)}
              aria-label={color}
              aria-pressed={form.accent === color}
              title={color}
            ></button>
          {/each}
        </div>
      </div>
    </section>

    {#if isHorizon}
      <!-- Horizon -->
      <section class="card st-card">
        <h3 class="st-title"><Sparkles size={15} /> {t.instance.settings.horizonSection}</h3>
        <div class="kv-row">
          <span class="muted">{t.instance.overview.version}</span>
          <span class="badge badge-accent">Minecraft {instance.mcVersion}</span>
        </div>
        <div class="kv-row">
          <span class="muted">{t.instance.settings.horizonVersion}</span>
          <span class="badge">{horizonInfo?.version ?? '—'}</span>
        </div>
        {#if horizonInfo?.gamePath}
          <div class="path-block">
            <span class="muted">{t.instance.settings.horizonGame}</span>
            <code>{horizonInfo.gamePath}</code>
          </div>
        {/if}
        {#if horizonInfo?.resourcesPath}
          <div class="path-block">
            <span class="muted">{t.instance.settings.horizonResources}</span>
            <code>{horizonInfo.resourcesPath}</code>
          </div>
        {/if}
        {#if horizonInfo?.gameHome}
          <div class="path-block">
            <span class="muted">{t.instance.settings.horizonHome}</span>
            <code>{horizonInfo.gameHome}</code>
          </div>
        {/if}
        <p class="muted st-note">{t.instance.settings.horizonNote}</p>
      </section>
    {:else if isBedrock}
      <!-- Bedrock Store app -->
      <section class="card st-card">
        <h3 class="st-title"><Sparkles size={15} /> {t.editions.bedrock}</h3>
        <div class="kv-row">
          <span class="muted">{t.instance.overview.edition}</span>
          <span class="badge badge-gold">{t.editions.bedrock}</span>
        </div>
        {#if bedrockInfo?.version}
          <div class="kv-row">
            <span class="muted">{t.instance.overview.bedrockStoreVersion}</span>
            <span class="badge">{bedrockInfo.version}</span>
          </div>
        {/if}
        <p class="muted st-note">{t.instance.overview.bedrockShared}</p>
      </section>
    {:else}
    <!-- Version & loader -->
    <section class="card st-card">
      <h3 class="st-title"><Loader2 size={15} /> {t.instance.settings.versionSection}</h3>
      <div class="kv-row">
        <span class="muted">{t.instance.overview.version}</span>
        <span class="badge badge-accent">Minecraft {instance.mcVersion}</span>
      </div>
      <div class="kv-row">
        <span class="muted">{t.instance.overview.loader}</span>
        <span class="badge">{loaderLabel(instance.loader)}</span>
      </div>
      {#if instance.loader !== 'vanilla'}
        <div class="field">
          <label class="field-label" for="loader-ver">{t.instance.settings.loaderVersion}</label>
          {#if loaderVersionsLoading}
            <div class="skeleton" style="height:38px"></div>
          {:else if loaderVersionsError}
            <p class="inline-error">{loaderVersionsError}</p>
          {:else}
            <select
              id="loader-ver"
              class="select"
              value={form.loaderVersion ?? ''}
              onchange={(e) => onLoaderVersionChange((e.currentTarget as HTMLSelectElement).value)}
            >
              {#if instance.loaderVersion && !loaderVersions.some((v) => v.version === instance.loaderVersion)}
                <option value={instance.loaderVersion}>{instance.loaderVersion}</option>
              {/if}
              {#each loaderVersions as lv (lv.version)}
                <option value={lv.version}>{lv.version}{lv.stable ? '' : ' (beta)'}</option>
              {/each}
            </select>
          {/if}
        </div>
        {#if loaderChanged}
          <p class="hint-box">
            <Loader2 size={13} /> {t.instance.settings.loaderReinstall}
          </p>
        {/if}
      {/if}
      <p class="muted st-note">{t.instance.settings.versionNote}</p>
    </section>

    <!-- Java -->
    <section class="card st-card">
      <h3 class="st-title"><Cpu size={15} /> {t.instance.settings.javaSection}</h3>
      <div class="field">
        <label class="field-label" for="java-choice">{t.instance.overview.java}</label>
        <select
          id="java-choice"
          class="select"
          value={javaChoice}
          onchange={(e) => onJavaChoice((e.currentTarget as HTMLSelectElement).value)}
        >
          <option value="auto">{t.instance.settings.javaAuto}</option>
          {#each app.java as j (j.path)}
            <option value={j.path}>
              Java {j.major} · {j.vendor ?? t.common.unknown} · {j.managed ? t.settings.java.managed : t.settings.java.system}
            </option>
          {/each}
          <option value="custom">{t.instance.settings.javaOverride}</option>
        </select>
      </div>
      {#if javaChoice === 'custom'}
        <div class="field">
          <label class="field-label" for="java-custom">{t.instance.settings.javaOverride}</label>
          <input
            id="java-custom"
            class="input mono-input"
            type="text"
            placeholder={t.instance.settings.javaPlaceholder}
            value={customJava}
            oninput={(e) => onCustomJava((e.currentTarget as HTMLInputElement).value)}
            spellcheck="false"
          />
        </div>
      {/if}
      {#if javaChoice === 'auto' && instance.javaMajor}
        <p class="muted st-note">Java {instance.javaMajor}</p>
      {/if}
      {#if javaPathDirty}
        <p class="hint-box"><Info size={13} /> {t.instance.settings.javaNote}</p>
      {/if}
    </section>

    <!-- Memory & performance -->
    <section class="card st-card">
      <h3 class="st-title"><Cpu size={15} /> {t.instance.settings.memorySection}</h3>
      <div class="field">
        <div class="label-row">
          <label class="field-label" for="mem-range">{t.instance.settings.memory}</label>
          <span class="mem-readout">{form.memoryMb} MB <span class="muted">≈ {memGb} GB</span></span>
        </div>
        <input
          id="mem-range"
          class="range"
          type="range"
          min="1024"
          max="16384"
          step="256"
          bind:value={form.memoryMb}
          style="--fill:{((form.memoryMb - 1024) / (16384 - 1024)) * 100}%"
        />
        <div class="range-scale muted"><span>1 GB</span><span>8 GB</span><span>16 GB</span></div>
        {#if form.memoryMb > 8192}
          <p class="warn-text">{t.instance.settings.memoryWarning}</p>
        {/if}
      </div>
      <div class="field">
        <label class="field-label" for="min-mem">{t.instance.settings.minMemory}</label>
        <input
          id="min-mem"
          class="input"
          type="number"
          min="0"
          step="256"
          placeholder={t.instance.settings.minMemoryPlaceholder}
          value={form.minMemoryMb ?? ''}
          oninput={(e) => {
            const v = Number((e.currentTarget as HTMLInputElement).value);
            form.minMemoryMb = Number.isFinite(v) && v > 0 ? v : null;
          }}
        />
      </div>
      <div class="field">
        <span class="field-label">{t.instance.settings.preset}</span>
        <div class="preset-list" role="radiogroup" aria-label={t.instance.settings.preset}>
          {#each app.jvmPresets as preset (preset)}
            <button
              type="button"
              role="radio"
              aria-checked={form.jvmPreset === preset}
              class="preset-option"
              class:selected={form.jvmPreset === preset}
              onclick={() => setPreset(preset)}
            >
              <span class="preset-dot"></span>
              <span>{presetLabels[preset] ?? preset}</span>
            </button>
          {/each}
        </div>
      </div>
      <div class="field">
        <label class="field-label" for="jvm-args">{t.instance.settings.jvmArgs}</label>
        <textarea
          id="jvm-args"
          class="textarea mono-input"
          rows="2"
          placeholder={t.instance.settings.jvmArgsPlaceholder}
          bind:value={jvmText}
          spellcheck="false"
        ></textarea>
      </div>
    </section>
    {/if}
  </div>

  <div class="st-col">
    <!-- Display & organization -->
    <section class="card st-card">
      <h3 class="st-title"><Monitor size={15} /> {t.instance.settings.displaySection}</h3>
      <div class="toggle-row">
        <div>
          <p class="toggle-title">{t.instance.settings.resolution}</p>
          <p class="muted toggle-desc">1280 × 720 default</p>
        </div>
        <Switch checked={resolutionOn} onChange={toggleResolution} label={t.instance.settings.resolution} />
      </div>
      {#if resolutionOn}
        <div class="res-inputs">
          <label class="field">
            <span class="field-label">{t.instance.settings.width}</span>
            <input
              class="input"
              type="number"
              min="320"
              max="7680"
              step="1"
              value={form.resolution?.width ?? 1280}
              oninput={(e) => {
                const v = Number((e.currentTarget as HTMLInputElement).value);
                form.resolution = { width: v || 1280, height: form.resolution?.height ?? 720 };
              }}
            />
          </label>
          <span class="res-x muted">×</span>
          <label class="field">
            <span class="field-label">{t.instance.settings.height}</span>
            <input
              class="input"
              type="number"
              min="240"
              max="4320"
              step="1"
              value={form.resolution?.height ?? 720}
              oninput={(e) => {
                const v = Number((e.currentTarget as HTMLInputElement).value);
                form.resolution = { width: form.resolution?.width ?? 1280, height: v || 720 };
              }}
            />
          </label>
        </div>
      {/if}
      {#if isHorizon || isBedrock}
        <p class="muted st-note">{isHorizon ? t.instance.settings.fullscreenNote : t.instance.settings.bedrockFullscreenNote}</p>
      {:else}
        <div class="toggle-row">
          <div>
            <p class="toggle-title">{t.instance.settings.fullscreen}</p>
          </div>
          <Switch bind:checked={form.fullscreen} label={t.instance.settings.fullscreen} />
        </div>
      {/if}
    </section>

    <section class="card st-card">
      <h3 class="st-title"><Tag size={15} /> {t.instance.settings.organization}</h3>
      <div class="field">
        <label class="field-label" for="inst-group">{t.instance.settings.group}</label>
        <input
          id="inst-group"
          class="input"
          type="text"
          list="group-options"
          placeholder={t.instance.settings.groupPlaceholder}
          value={form.group ?? ''}
          oninput={(e) => (form.group = (e.currentTarget as HTMLInputElement).value || null)}
        />
        <datalist id="group-options">
          {#each groups as g}<option value={g}></option>{/each}
        </datalist>
      </div>
      <div class="field">
        <span class="field-label">{t.instance.settings.tags}</span>
        <div class="tags-wrap">
          {#each form.tags as tag (tag)}
            <span class="tag-chip">
              {tag}
              <button type="button" onclick={() => removeTag(tag)} aria-label="{t.common.remove} {tag}">
                <X size={12} />
              </button>
            </span>
          {/each}
          <form
            class="tag-form"
            onsubmit={(e) => {
              e.preventDefault();
              void addTag();
            }}
          >
            <input
              class="input tag-input"
              type="text"
              placeholder={t.instance.settings.tagsPlaceholder}
              bind:value={tagInput}
              aria-label={t.instance.settings.tags}
            />
            <button type="submit" class="btn btn-secondary btn-icon btn-sm" aria-label={t.common.save}>
              <Plus size={15} />
            </button>
          </form>
        </div>
      </div>
      <div class="toggle-row">
        <div>
          <p class="toggle-title"><Star size={13} /> {t.instance.settings.favorite}</p>
          <p class="muted toggle-desc">{t.instance.settings.favoriteText}</p>
        </div>
        <Switch bind:checked={form.favorite} label={t.instance.settings.favorite} />
      </div>
    </section>

    <section class="card st-card">
      <h3 class="st-title"><FolderOpen size={15} /> {t.instance.settings.manageSection}</h3>
      <div class="danger-grid">
        {#if !isBedrock}
          <button type="button" class="btn btn-secondary" onclick={onOpenFolder}>
            <FolderOpen size={15} /> {t.instance.settings.openFolder}
          </button>
        {/if}
        <button type="button" class="btn btn-secondary" onclick={onDuplicate}>
          <Copy size={15} /> {t.instance.settings.duplicate}
        </button>
        {#if !isBedrock}
          <button type="button" class="btn btn-secondary" onclick={onExport}>
            <Download size={15} /> {t.instance.settings.export}
          </button>
        {/if}
      </div>
    </section>

    <section class="card st-card danger">
      <h3 class="st-title"><Trash2 size={15} /> {t.instance.settings.dangerSection}</h3>
      <div class="danger-grid">
        <button type="button" class="btn btn-danger" onclick={onDeleted}>
          <Trash2 size={15} /> {t.instance.settings.delete}
        </button>
      </div>
    </section>
  </div>
</div>

{#if dirty}
  <div class="save-bar" role="region" aria-label={t.common.save}>
    <span class="save-dot"></span>
    <span class="save-text">{t.instance.settings.unsaved}</span>
    <button type="button" class="btn btn-ghost" onclick={discard} disabled={saving}>{t.common.cancel}</button>
    <button type="button" class="btn btn-primary" onclick={save} disabled={saving}>
      <Save size={15} /> {saving ? t.common.saving : loaderChanged ? t.instance.settings.saveReinstall : t.common.save}
    </button>
  </div>
{/if}

<style>
  .settings-tab {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr);
    gap: 18px;
    align-items: start;
    padding-bottom: 70px;
  }
  .st-col {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }
  .st-card {
    padding: 18px 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .st-card.danger {
    border-color: color-mix(in srgb, var(--danger) 28%, var(--border));
  }
  .st-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14.5px;
  }
  .st-title :global(svg) {
    color: var(--accent-2);
  }
  .st-card.danger .st-title :global(svg) {
    color: var(--danger);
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
    display: inline-flex;
    align-items: center;
    gap: 5px;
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
  .icon-grid {
    display: grid;
    grid-template-columns: repeat(9, minmax(0, 1fr));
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
    border-color: var(--border-strong);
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
    display: grid;
    place-items: center;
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
  .swatch-auto {
    background: var(--surface-2);
    color: var(--text-2);
  }
  .kv-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 13px;
  }
  .st-note {
    font-size: 12px;
    line-height: 1.5;
  }
  .path-block {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
  }
  .path-block code {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
    overflow-wrap: anywhere;
    color: var(--text-2);
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .hint-box {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    padding: 9px 11px;
    border-radius: var(--radius-sm);
    font-size: 12px;
    line-height: 1.45;
    background: var(--gold-soft);
    color: var(--gold-2);
    border: 1px solid color-mix(in srgb, var(--gold) 30%, transparent);
  }
  .hint-box :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .inline-error {
    font-size: 12px;
    color: var(--warning);
    line-height: 1.45;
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
    transition: transform var(--dur-fast) var(--ease-spring);
  }
  .range::-webkit-slider-thumb:hover {
    transform: scale(1.15);
  }
  .range::-moz-range-thumb {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #fff;
    border: 2px solid var(--accent);
    cursor: grab;
  }
  .range-scale {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
  }
  .warn-text {
    font-size: 12px;
    color: var(--warning);
  }
  .preset-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .preset-option {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 12px;
    text-align: left;
    font-size: 12.5px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
    color: var(--text-2);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .preset-option:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .preset-option.selected {
    border-color: var(--accent);
    background: var(--accent-softer);
    color: var(--text);
  }
  .preset-dot {
    width: 14px;
    height: 14px;
    flex: none;
    border-radius: 50%;
    border: 2px solid var(--border-strong);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      box-shadow var(--dur-fast) var(--ease-out);
  }
  .preset-option.selected .preset-dot {
    border-color: var(--accent);
    box-shadow: inset 0 0 0 3px var(--surface-0), inset 0 0 0 10px var(--accent);
  }
  .mono-input {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 12px;
  }
  .toggle-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
  }
  .toggle-title {
    font-size: 13px;
    font-weight: 600;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .toggle-desc {
    font-size: 12px;
    margin-top: 2px;
    line-height: 1.4;
  }
  .res-inputs {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }
  .res-x {
    padding-bottom: 9px;
  }
  .tags-wrap {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }
  .tag-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 6px 0 11px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent-2);
    font-size: 12px;
    font-weight: 600;
    border: 1px solid color-mix(in srgb, var(--accent) 30%, transparent);
  }
  .tag-chip button {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    opacity: 0.7;
  }
  .tag-chip button:hover {
    opacity: 1;
    background: color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .tag-form {
    display: flex;
    gap: 6px;
    flex: 1 1 180px;
    min-width: 150px;
  }
  .tag-input {
    height: 32px;
    font-size: 12.5px;
  }
  .danger-grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .danger-grid .btn {
    height: 36px;
    font-size: 12.5px;
    padding: 0 10px;
  }
  .save-bar {
    position: sticky;
    bottom: 10px;
    z-index: 4;
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: -56px;
    padding: 10px 14px;
    border-radius: var(--radius-md);
    background: color-mix(in srgb, var(--surface-1) 92%, transparent);
    backdrop-filter: blur(16px);
    -webkit-backdrop-filter: blur(16px);
    border: 1px solid var(--border-strong);
    box-shadow: var(--shadow-2);
    animation: rise var(--dur-base) var(--ease-out) both;
  }
  .save-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--gold);
    box-shadow: 0 0 10px var(--gold);
    flex: none;
  }
  .save-text {
    font-size: 13px;
    font-weight: 600;
    flex: 1;
  }
  @media (max-width: 1000px) {
    .settings-tab {
      grid-template-columns: 1fr;
    }
  }
</style>
