<script lang="ts">
  import { onMount } from 'svelte';
  import {
    Terminal,
    Copy,
    Trash2,
    Search,
    FileText,
    TriangleAlert,
    UploadCloud,
    ArrowDownToLine,
    X,
    Play,
  } from 'lucide-svelte';
  import { app } from '../../stores/app.svelte';
  import { t, fmt } from '../../i18n';
  import { copyText } from '../../api/ipc';
  import { listInstanceLogs, readInstanceLog } from '../../api/instances';
  import { errorDetails, errorMessage, formatBytes, formatDateTime } from '../../format';
  import { toasts } from '../../stores/toasts.svelte';
  import type { LogEntry } from '../../api/types';
  import Modal from '../../components/Modal.svelte';
  import EmptyState from '../../components/EmptyState.svelte';

  let { instanceId }: { instanceId: string } = $props();

  type FilterKey = 'all' | 'errors' | 'warnings' | 'stdout' | 'stderr';
  const ROW = 22;

  let filter = $state<FilterKey>('all');
  let search = $state('');
  let follow = $state(true);
  let viewport = $state<HTMLDivElement | null>(null);
  let viewportH = $state(420);
  let scrollTop = $state(0);
  let logs = $state<LogEntry[]>([]);
  let logsLoading = $state(true);
  let viewingName = $state<string | null>(null);
  let viewingContent = $state('');
  let viewingOpen = $state(false);
  let viewingLoading = $state(false);

  const phase = $derived(app.phases[instanceId] ?? 'idle');
  const running = $derived(phase === 'running');
  const allLines = $derived(app.consoleFor(instanceId));

  const lines = $derived.by(() => {
    const q = search.trim().toLowerCase();
    return allLines.filter((ln) => {
      if (filter === 'errors') {
        const isErr = ln.stream === 'stderr' || /ERROR|FATAL|Exception|Caused by/i.test(ln.line);
        if (!isErr) return false;
      } else if (filter === 'warnings') {
        if (!/WARN/.test(ln.line)) return false;
      } else if (filter === 'stdout' && ln.stream !== 'stdout') {
        return false;
      } else if (filter === 'stderr' && ln.stream !== 'stderr') {
        return false;
      }
      if (q && !ln.line.toLowerCase().includes(q)) return false;
      return true;
    });
  });

  const start = $derived(Math.max(0, Math.floor(scrollTop / ROW) - 8));
  const visibleCount = $derived(Math.ceil(viewportH / ROW) + 18);
  const end = $derived(Math.min(lines.length, start + visibleCount));
  const slice = $derived(lines.slice(start, end));

  function onScroll() {
    if (!viewport) return;
    scrollTop = viewport.scrollTop;
    const nearBottom = viewport.scrollHeight - viewport.scrollTop - viewport.clientHeight < 40;
    if (!nearBottom && follow) follow = false;
  }

  // Follow the tail while the user has not scrolled away.
  $effect(() => {
    const count = lines.length;
    if (follow && viewport && count >= 0) {
      viewport.scrollTop = viewport.scrollHeight;
      scrollTop = viewport.scrollTop;
    }
  });

  // Switch filter/search jumps back to the bottom.
  $effect(() => {
    const deps = [filter, search];
    if (deps.length > 0 && viewport) {
      viewport.scrollTop = viewport.scrollHeight;
      scrollTop = viewport.scrollTop;
    }
  });

  $effect(() => {
    const iid = instanceId;
    if (!iid) return;
    logsLoading = true;
    void loadLogs(iid);
  });

  async function loadLogs(iid: string) {
    try {
      logs = await listInstanceLogs(iid);
    } catch {
      logs = [];
    } finally {
      logsLoading = false;
    }
  }

  onMount(() => {
    if (!viewport) return;
    const ro = new ResizeObserver(() => {
      if (viewport) viewportH = viewport.clientHeight;
    });
    ro.observe(viewport);
    viewportH = viewport.clientHeight;
    return () => ro.disconnect();
  });

  function scrollToBottom() {
    follow = true;
    if (viewport) {
      viewport.scrollTop = viewport.scrollHeight;
      scrollTop = viewport.scrollTop;
    }
  }

  async function copyConsole() {
    const text = lines.map((l) => l.line).join('\n');
    const ok = await copyText(text);
    if (ok) toasts.success(t.instance.logs.copied);
    else toasts.error(t.toasts.clipboardError);
  }

  async function openLog(entry: LogEntry) {
    viewingName = entry.name;
    viewingOpen = true;
    viewingLoading = true;
    viewingContent = '';
    try {
      viewingContent = await readInstanceLog(instanceId, entry.name);
    } catch (e) {
      viewingContent = errorMessage(e);
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      viewingLoading = false;
    }
  }

  async function copyViewed() {
    const ok = await copyText(viewingContent);
    if (ok) toasts.success(t.common.copied);
  }

  function baseName(name: string): string {
    return name.split('/').pop() ?? name;
  }

  const filters: { id: FilterKey; label: string }[] = [
    { id: 'all', label: t.instance.logs.filterAll },
    { id: 'errors', label: t.instance.logs.filterErrors },
    { id: 'warnings', label: t.instance.logs.filterWarnings },
    { id: 'stdout', label: t.instance.logs.filterStdout },
    { id: 'stderr', label: t.instance.logs.filterStderr },
  ];
</script>

<div class="logs">
  <section class="console-card card-quiet">
    <header class="console-head">
      <div class="console-title">
        <span class="term-dots" aria-hidden="true"><i></i><i></i><i></i></span>
        <h3><Terminal size={15} /> {t.instance.logs.title}</h3>
        {#if running}
          <span class="live-badge"><i class="live-dot"></i>{t.play.running}</span>
        {:else}
          <span class="badge">{t.instance.logs.live}</span>
        {/if}
      </div>
      <div class="console-tools">
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          onclick={() => {
            follow = true;
            scrollToBottom();
          }}
          class:active-tool={follow}
          title={t.instance.logs.autoScroll}
          aria-label={t.instance.logs.autoScroll}
          aria-pressed={follow}
        >
          <ArrowDownToLine size={15} />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          onclick={copyConsole}
          title={t.instance.logs.copy}
          aria-label={t.instance.logs.copy}
          disabled={lines.length === 0}
        >
          <Copy size={15} />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-icon btn-sm"
          onclick={() => app.clearConsole(instanceId)}
          title={t.instance.logs.clear}
          aria-label={t.instance.logs.clear}
          disabled={allLines.length === 0}
        >
          <Trash2 size={15} />
        </button>
      </div>
    </header>

    <div class="console-filters">
      <div class="filter-chips no-scrollbar" role="group" aria-label={t.instance.logs.filterAll}>
        {#each filters as f (f.id)}
          <button
            type="button"
            class="chip chip-xs"
            class:active={filter === f.id}
            aria-pressed={filter === f.id}
            onclick={() => (filter = f.id)}
          >
            {f.label}
          </button>
        {/each}
      </div>
      <div class="console-search">
        <Search size={13} aria-hidden="true" />
        <input
          class="input input-xs"
          type="search"
          placeholder={t.instance.logs.searchPlaceholder}
          bind:value={search}
          aria-label={t.instance.logs.searchPlaceholder}
        />
      </div>
    </div>

    <!-- Focusable so the log can be scrolled with the keyboard. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="console-view"
      bind:this={viewport}
      onscroll={onScroll}
      role="log"
      aria-label={t.instance.logs.title}
      tabindex="0"
    >
      {#if lines.length === 0}
        <div class="console-empty">
          {#if allLines.length === 0}
            <Terminal size={26} />
            <p>{t.instance.logs.waiting}</p>
            <button type="button" class="btn btn-secondary btn-sm" onclick={() => app.launch(instanceId)}>
              <Play size={13} fill="currentColor" /> {t.play.idle}
            </button>
          {:else}
            <p class="muted">{t.library.noResults}</p>
          {/if}
        </div>
      {:else}
        <div class="console-inner" style="height: {lines.length * ROW}px">
          <div class="console-slice" style="transform: translateY({start * ROW}px)">
            {#each slice as ln, i (start + i)}
              <div
                class="log-line"
                class:err={ln.stream === 'stderr'}
                class:warn={ln.stream !== 'stderr' && /\/WARN\]|\bWARN\b/.test(ln.line)}
                class:sys={ln.stream === 'system'}
                title={ln.line}
              >{ln.line || ' '}</div>
            {/each}
          </div>
        </div>
      {/if}
    </div>

    <footer class="console-foot">
      <span class="muted">{fmt(t.instance.logs.lines, { n: lines.length })}</span>
      {#if allLines.length !== lines.length}
        <span class="muted">· {allLines.length}</span>
      {/if}
      <span class="muted">· {t.instance.logs.autoScroll}: {follow ? t.common.yes : t.common.no}</span>
    </footer>
  </section>

  <aside class="logs-side">
    <div class="side-head">
      <h3><FileText size={15} /> {t.instance.logs.saved}</h3>
      <button
        type="button"
        class="btn btn-ghost btn-sm"
        disabled
        title={t.instance.logs.uploadStub}
        aria-label="{t.instance.logs.upload} — {t.instance.logs.uploadStub}"
      >
        <UploadCloud size={14} /> {t.instance.logs.upload}
      </button>
    </div>
    {#if logsLoading}
      <div class="skeleton" style="height:54px"></div>
      <div class="skeleton" style="height:54px;margin-top:8px"></div>
    {:else if logs.length === 0}
      <EmptyState icon={FileText} title={t.instance.logs.noLogs} text={t.instance.logs.noLogsText} compact />
    {:else}
      <ul class="log-list">
        {#each logs as entry, i (entry.name)}
          <li class="stagger-item" style="--i:{i}">
            <button
              type="button"
              class="log-item"
              class:crash={entry.kind === 'crash'}
              class:selected={viewingName === entry.name && viewingOpen}
              onclick={() => openLog(entry)}
            >
              <span class="log-icon">
                {#if entry.kind === 'crash'}<TriangleAlert size={16} />{:else}<FileText size={16} />{/if}
              </span>
              <span class="log-copy">
                <span class="log-name">{baseName(entry.name)}</span>
                <span class="muted log-meta">
                  {formatBytes(entry.size)} · {entry.modifiedMs ? formatDateTime(entry.modifiedMs) : '—'}
                </span>
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <p class="muted side-note">{t.instance.logs.uploadStub}</p>
  </aside>
</div>

<Modal bind:open={viewingOpen} title={viewingName ? baseName(viewingName) : ''} subtitle={viewingName ?? ''} size="lg">
  {#snippet children()}
    {#if viewingLoading}
      <div class="skeleton" style="height:260px"></div>
    {:else}
      <pre class="log-viewer">{viewingContent}</pre>
    {/if}
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={copyViewed} disabled={viewingLoading}>
      <Copy size={14} /> {t.common.copy}
    </button>
    <button type="button" class="btn btn-primary" onclick={() => (viewingOpen = false)}>
      <X size={14} /> {t.common.close}
    </button>
  {/snippet}
</Modal>

<style>
  .logs {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 280px;
    gap: 16px;
    align-items: start;
  }
  .console-card {
    border-radius: var(--radius-lg);
    overflow: hidden;
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: var(--surface-0);
    box-shadow: var(--shadow-1);
  }
  .console-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 10px 12px 10px 14px;
    border-bottom: 1px solid var(--border);
    background: var(--surface-1);
  }
  .console-title {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .console-title h3 {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13.5px;
  }
  .term-dots {
    display: inline-flex;
    gap: 5px;
    margin-right: 2px;
  }
  .term-dots i {
    width: 9px;
    height: 9px;
    border-radius: 50%;
    background: var(--surface-3);
  }
  .term-dots i:first-child {
    background: #ff6159;
  }
  .term-dots i:nth-child(2) {
    background: #ffbd2e;
  }
  .term-dots i:nth-child(3) {
    background: #28c840;
  }
  .live-badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 9px;
    border-radius: 999px;
    background: var(--success-soft);
    color: var(--success);
    font-size: 11px;
    font-weight: 700;
  }
  .live-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--success);
    animation: log-pulse 1.5s ease-out infinite;
  }
  @keyframes log-pulse {
    0% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--success) 65%, transparent);
    }
    70% {
      box-shadow: 0 0 0 6px transparent;
    }
    100% {
      box-shadow: 0 0 0 0 transparent;
    }
  }
  .console-tools {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .active-tool {
    color: var(--accent-2);
    background: var(--accent-soft);
  }
  .console-filters {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--border);
    flex-wrap: wrap;
    background: var(--surface-0);
  }
  .filter-chips {
    display: flex;
    gap: 5px;
    overflow-x: auto;
    flex: 1;
  }
  .chip-xs {
    height: 24px;
    padding: 0 9px;
    font-size: 11.5px;
  }
  .console-search {
    position: relative;
    display: flex;
    align-items: center;
    flex: 0 1 170px;
  }
  .console-search > :global(svg) {
    position: absolute;
    left: 8px;
    color: var(--text-muted);
    pointer-events: none;
  }
  .input-xs {
    height: 26px;
    font-size: 12px;
    padding: 0 8px 0 26px;
    border-radius: 8px;
  }
  .console-view {
    position: relative;
    height: 400px;
    overflow-y: auto;
    overflow-x: hidden;
    background:
      radial-gradient(500px 200px at 100% 0%, var(--accent-softer), transparent 70%),
      #05070f;
    outline: none;
  }
  .console-view:focus-visible {
    box-shadow: inset 0 0 0 2px var(--accent);
    border-radius: 0;
  }
  .console-inner {
    position: relative;
    width: 100%;
  }
  .console-slice {
    position: absolute;
    left: 0;
    right: 0;
    top: 0;
    will-change: transform;
  }
  .log-line {
    height: 22px;
    line-height: 22px;
    padding: 0 14px;
    font-family: ui-monospace, 'Cascadia Code', 'JetBrains Mono', Consolas, monospace;
    font-size: 11.8px;
    color: #b8c4e6;
    white-space: pre;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .log-line.warn {
    color: #ffd27a;
  }
  .log-line.err {
    color: #ff8f9b;
  }
  .log-line.sys {
    color: #8fb0ff;
    font-style: italic;
  }
  .console-empty {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    color: #5d6a92;
    text-align: center;
    padding: 20px;
    font-size: 13px;
  }
  .console-empty p {
    max-width: 300px;
  }
  .console-foot {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-top: 1px solid var(--border);
    font-size: 11.5px;
    background: var(--surface-1);
  }
  .logs-side {
    min-width: 0;
  }
  .side-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 10px;
  }
  .side-head h3 {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 13.5px;
  }
  .side-head h3 :global(svg) {
    color: var(--accent-2);
  }
  .log-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .log-item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    text-align: left;
    padding: 9px 10px;
    border-radius: var(--radius-sm);
    background: var(--surface-1);
    border: 1px solid var(--border);
    transition:
      border-color var(--dur-fast) var(--ease-out),
      background-color var(--dur-fast) var(--ease-out),
      transform var(--dur-fast) var(--ease-spring);
  }
  .log-item:hover {
    border-color: var(--border-strong);
    transform: translate3d(0, -1px, 0);
  }
  .log-item.selected {
    border-color: var(--accent);
    background: var(--accent-softer);
  }
  .log-item.crash .log-icon {
    color: var(--danger);
    background: var(--danger-soft);
  }
  .log-icon {
    flex: none;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .log-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .log-name {
    font-weight: 600;
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
  }
  .log-meta {
    font-size: 11.5px;
    margin-top: 1px;
  }
  .side-note {
    margin-top: 12px;
    font-size: 11.5px;
    line-height: 1.5;
  }
  .log-viewer {
    margin: 0;
    padding: 14px;
    max-height: 52vh;
    overflow: auto;
    border-radius: var(--radius-sm);
    background: #05070f;
    border: 1px solid var(--border);
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.8px;
    line-height: 1.55;
    color: #b8c4e6;
    white-space: pre;
  }
  @media (max-width: 1000px) {
    .logs {
      grid-template-columns: 1fr;
    }
  }
</style>
