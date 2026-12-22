<script lang="ts">
  import {
    Tag,
    X,
    Plus,
    Save,
    Rocket,
    Star,
    Globe,
    Gamepad2,
    Map,
    Clock3,
    Info,
  } from 'lucide-svelte';
  import type { Instance } from '../../api/types';
  import { app } from '../../stores/app.svelte';
  import { t } from '../../i18n';
  import { formatDate, formatPlaytime, loaderLabel, timeAgo } from '../../format';
  import { toasts } from '../../stores/toasts.svelte';
  import PlayButton from '../../components/PlayButton.svelte';
  import { listInstanceFiles } from '../../api/instances';

  let { instance }: { instance: Instance } = $props();

  let notes = $state('');
  let notesSyncedFor = $state('');
  let savingNotes = $state(false);
  let notesSaved = $state(false);
  let quickMode = $state<'none' | 'server' | 'world'>('none');
  let serverAddr = $state('');
  let worldName = $state('');
  let worlds = $state<string[]>([]);
  let tagInput = $state('');
  let groupInput = $state('');

  // Reset local form fields when switching between instances.
  $effect(() => {
    const id = instance.id;
    if (notesSyncedFor !== id) {
      notes = instance.notes;
      notesSyncedFor = id;
      groupInput = instance.group ?? '';
      quickMode = 'none';
      serverAddr = '';
      worldName = '';
    }
  });

  $effect(() => {
    const iid = instance.id;
    if (isBedrock) {
      worlds = [];
      return;
    }
    if (instance.loader === 'vanilla' && quickMode === 'none') {
      worlds = [];
      return;
    }
    void listInstanceFiles(iid, 'saves')
      .then((entries) => {
        worlds = entries.filter((e) => e.isDir).map((e) => e.name);
        if (!worldName && worlds.length > 0) worldName = worlds[0];
      })
      .catch(() => {
        worlds = [];
      });
  });

  const quickPlay = $derived.by(() => {
    if (quickMode === 'server') {
      const raw = serverAddr.trim();
      if (!raw) return null;
      const addr = /:\d+$/.test(raw) ? raw : `${raw}:25565`;
      return `multiplayer:${addr.replace(/\s+/g, '')}`;
    }
    if (quickMode === 'world' && worldName) return `singleplayer:${worldName}`;
    return null;
  });

  const notesDirty = $derived(notes !== instance.notes);
  $effect(() => {
    // Any edit clears the "saved" confirmation.
    if (notes !== undefined) notesSaved = false;
  });
  const groupDirty = $derived((instance.group ?? '') !== groupInput.trim());

  async function saveNotes() {
    savingNotes = true;
    const saved = await app.saveInstance({ ...instance, notes });
    savingNotes = false;
    if (saved) {
      notesSaved = true;
      toasts.success(t.instance.overview.notesSaved);
    }
  }

  async function saveGroup() {
    await app.saveInstance({ ...instance, group: groupInput.trim() || null });
  }

  async function addTag() {
    const value = tagInput.trim().toLowerCase();
    if (!value) return;
    tagInput = '';
    if (instance.tags.includes(value)) return;
    await app.saveInstance({ ...instance, tags: [...instance.tags, value] });
  }

  async function removeTag(tag: string) {
    await app.saveInstance({ ...instance, tags: instance.tags.filter((x) => x !== tag) });
  }

  async function toggleFavorite() {
    await app.saveInstance({ ...instance, favorite: !instance.favorite });
  }

  const javaLabel = $derived.by(() => {
    if (instance.javaPath) return instance.javaPath;
    if (instance.javaMajor) return `Java ${instance.javaMajor}`;
    return t.instance.overview.javaAuto;
  });

  const isHorizon = $derived(instance.edition === 'horizon');
  const isBedrock = $derived(instance.edition === 'bedrock');
  const horizonInfo = $derived(app.editions.find((e) => e.id === 'horizon') ?? null);
  const bedrockInfo = $derived(app.editions.find((e) => e.id === 'bedrock') ?? null);
</script>

<div class="overview">
  <div class="ov-main">
    {#if isBedrock}
      <section class="card ov-card">
        <div class="ov-card-head">
          <h3><Info size={16} /> {t.editions.bedrock}</h3>
        </div>
        <p class="muted ov-hint">{t.editions.bedrockDirect}</p>
        <p class="muted ov-hint">{t.instance.overview.bedrockShared}</p>
        <div class="qp-play">
          <PlayButton {instance} size="md" />
        </div>
      </section>
    {:else}
    <section class="card ov-card">
      <div class="ov-card-head">
        <h3><Rocket size={16} /> {t.instance.overview.quickPlay}</h3>
      </div>
      <p class="muted ov-hint">{t.instance.overview.quickPlayText}</p>
      <div class="qp-modes" role="radiogroup" aria-label={t.instance.overview.quickPlay}>
        <button
          type="button"
          role="radio"
          aria-checked={quickMode === 'none'}
          class="chip"
          class:active={quickMode === 'none'}
          onclick={() => (quickMode = 'none')}
        >
          {t.instance.overview.quickPlayNone}
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={quickMode === 'server'}
          class="chip"
          class:active={quickMode === 'server'}
          onclick={() => (quickMode = 'server')}
        >
          <Globe size={13} /> {t.instance.overview.quickPlayServer}
        </button>
        <button
          type="button"
          role="radio"
          aria-checked={quickMode === 'world'}
          class="chip"
          class:active={quickMode === 'world'}
          onclick={() => (quickMode = 'world')}
        >
          <Map size={13} /> {t.instance.overview.quickPlayWorld}
        </button>
      </div>
      {#if quickMode === 'server'}
        <label class="field">
          <span class="field-label">{t.instance.overview.quickPlayServer}</span>
          <input
            class="input"
            type="text"
            placeholder={t.instance.overview.serverPlaceholder}
            bind:value={serverAddr}
            spellcheck="false"
          />
        </label>
      {:else if quickMode === 'world'}
        <label class="field">
          <span class="field-label">{t.instance.overview.quickPlayWorld}</span>
          {#if worlds.length > 0}
            <select class="select" bind:value={worldName}>
              {#each worlds as w}
                <option value={w}>{w}</option>
              {/each}
            </select>
          {:else}
            <input
              class="input"
              type="text"
              placeholder={t.instance.overview.worldPlaceholder}
              bind:value={worldName}
            />
          {/if}
        </label>
      {/if}
      <div class="qp-play">
        <PlayButton {instance} {quickPlay} size="md" />
        {#if quickPlay}
          <code class="qp-code">{quickPlay}</code>
        {/if}
      </div>
    </section>
    {/if}

    <section class="card ov-card">
      <div class="ov-card-head">
        <h3><Info size={16} /> {t.instance.overview.about}</h3>
      </div>
      <label class="sr-only" for="notes-area">{t.instance.overview.notesPlaceholder}</label>
      <textarea
        id="notes-area"
        class="textarea notes-area"
        rows="5"
        placeholder={t.instance.overview.notesPlaceholder}
        bind:value={notes}
      ></textarea>
      <div class="notes-actions">
        {#if notesDirty}
          <span class="dirty-dot"></span>
          <button type="button" class="btn btn-ghost btn-sm" onclick={() => (notes = instance.notes)}>
            {t.common.cancel}
          </button>
          <button type="button" class="btn btn-primary btn-sm" onclick={saveNotes} disabled={savingNotes}>
            <Save size={14} /> {savingNotes ? t.common.saving : t.instance.overview.saveNotes}
          </button>
        {:else if notesSaved}
          <span class="muted saved-hint">{t.common.saved}</span>
        {/if}
      </div>
    </section>

    <section class="card ov-card">
      <div class="ov-card-head">
        <h3><Tag size={16} /> {t.instance.overview.tags}</h3>
      </div>
      <div class="tags-wrap">
        {#each instance.tags as tag (tag)}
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
            placeholder={t.instance.overview.tagsPlaceholder}
            bind:value={tagInput}
            aria-label={t.instance.overview.tags}
          />
          <button type="submit" class="btn btn-secondary btn-icon btn-sm" aria-label={t.common.save} title={t.common.save}>
            <Plus size={15} />
          </button>
        </form>
      </div>
    </section>
  </div>

  <aside class="ov-side">
    <section class="card ov-card details">
      <div class="ov-card-head">
        <h3>{t.instance.overview.details}</h3>
      </div>
      <dl class="detail-list">
        {#if isHorizon}
          <div>
            <dt>{t.instance.overview.edition}</dt>
            <dd><span class="badge badge-gold">{t.editions.horizon}</span></dd>
          </div>
          <div>
            <dt>{t.instance.overview.version}</dt>
            <dd><span class="badge badge-accent">Minecraft {instance.mcVersion}</span></dd>
          </div>
          {#if horizonInfo?.version}
            <div>
              <dt>{t.instance.overview.horizonVersion}</dt>
              <dd class="mono-sm">{horizonInfo.version}</dd>
            </div>
          {/if}
          {#if horizonInfo?.gameHome}
            <div>
              <dt>{t.instance.overview.gameDir}</dt>
              <dd class="wrap mono-sm">{horizonInfo.gameHome}</dd>
            </div>
          {/if}
        {:else if isBedrock}
          <div>
            <dt>{t.instance.overview.edition}</dt>
            <dd><span class="badge badge-gold">{t.editions.bedrock}</span></dd>
          </div>
          {#if bedrockInfo?.version}
            <div>
              <dt>{t.instance.overview.bedrockStoreVersion}</dt>
              <dd class="mono-sm">{bedrockInfo.version}</dd>
            </div>
          {/if}
        {:else}
          <div>
            <dt>{t.instance.overview.version}</dt>
            <dd><span class="badge badge-accent">{instance.mcVersion}</span></dd>
          </div>
          <div>
            <dt>{t.instance.overview.loader}</dt>
            <dd>{loaderLabel(instance.loader)}</dd>
          </div>
          {#if instance.loaderVersion}
            <div>
              <dt>{t.instance.overview.loaderVersion}</dt>
              <dd class="mono-sm">{instance.loaderVersion}</dd>
            </div>
          {/if}
          <div>
            <dt>{t.instance.overview.java}</dt>
            <dd class="wrap">{javaLabel}</dd>
          </div>
          <div>
            <dt>{t.instance.overview.memory}</dt>
            <dd>{instance.memoryMb} MB</dd>
          </div>
        {/if}
        <div>
          <dt>{t.instance.overview.playtime}</dt>
          <dd><Clock3 size={12} /> {formatPlaytime(instance.playtimeSecs)}</dd>
        </div>
        <div>
          <dt>{t.instance.overview.lastPlayed}</dt>
          <dd>{instance.lastPlayedAt ? timeAgo(instance.lastPlayedAt) : t.time.never}</dd>
        </div>
        <div>
          <dt>{t.instance.overview.created}</dt>
          <dd>{formatDate(instance.createdAt)}</dd>
        </div>
      </dl>
      <hr class="divider" />
      <div class="group-row">
        <label class="field-label" for="group-input"><Gamepad2 size={13} /> {t.instance.overview.group}</label>
        <div class="group-form">
          <input
            id="group-input"
            class="input"
            type="text"
            placeholder={t.instance.overview.groupPlaceholder}
            bind:value={groupInput}
          />
          {#if groupDirty}
            <button type="button" class="btn btn-primary btn-sm" onclick={saveGroup}>{t.common.save}</button>
          {/if}
        </div>
      </div>
      <button
        type="button"
        class="btn btn-secondary fav-btn"
        class:faved={instance.favorite}
        onclick={toggleFavorite}
        aria-pressed={instance.favorite}
      >
        <Star size={15} fill={instance.favorite ? 'currentColor' : 'none'} />
        {instance.favorite ? t.library.unfavorite : t.library.favorite}
      </button>
    </section>
  </aside>
</div>

<style>
  .overview {
    display: grid;
    grid-template-columns: minmax(0, 1.45fr) minmax(260px, 0.8fr);
    gap: 20px;
    align-items: start;
  }
  .ov-main {
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }
  .ov-side {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .ov-card {
    padding: 18px 20px;
  }
  .ov-card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 10px;
  }
  .ov-card-head h3 {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 14.5px;
  }
  .ov-card-head h3 :global(svg) {
    color: var(--accent-2);
  }
  .ov-hint {
    font-size: 12.5px;
    margin-bottom: 12px;
  }
  .qp-modes {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 12px;
  }
  .field-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .qp-play {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
    margin-top: 16px;
  }
  .qp-code {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--surface-inset);
    border: 1px solid var(--border);
    color: var(--text-muted);
  }
  .notes-area {
    min-height: 112px;
  }
  .notes-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 10px;
    min-height: 30px;
  }
  .dirty-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--gold);
    margin-right: auto;
  }
  .saved-hint {
    font-size: 12px;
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
    color: inherit;
    opacity: 0.7;
  }
  .tag-chip button:hover {
    opacity: 1;
    background: color-mix(in srgb, var(--accent) 25%, transparent);
  }
  .tag-form {
    display: flex;
    gap: 6px;
    flex: 1 1 200px;
    min-width: 160px;
  }
  .tag-input {
    height: 32px;
    font-size: 12.5px;
  }
  .detail-list {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .detail-list > div {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 14px;
  }
  .detail-list dt {
    font-size: 12px;
    color: var(--text-muted);
    flex: none;
  }
  .detail-list dd {
    margin: 0;
    font-size: 12.5px;
    font-weight: 500;
    text-align: right;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
  }
  .detail-list dd.wrap {
    overflow-wrap: anywhere;
  }
  .mono-sm {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
  }
  .details .divider {
    margin: 14px 0;
  }
  .group-row {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .group-form {
    display: flex;
    gap: 6px;
  }
  .fav-btn {
    width: 100%;
    margin-top: 14px;
    height: 34px;
  }
  .fav-btn.faved {
    color: var(--gold-2);
    border-color: color-mix(in srgb, var(--gold) 40%, transparent);
    background: transparent;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  @media (max-width: 980px) {
    .overview {
      grid-template-columns: 1fr;
    }
  }
</style>
