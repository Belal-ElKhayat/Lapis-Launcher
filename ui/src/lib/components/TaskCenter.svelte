<script lang="ts">
  import { X, CheckCircle2, XCircle, Ban, Terminal, Clock, Activity } from 'lucide-svelte';
  import Drawer from './Drawer.svelte';
  import ProgressBar from './ProgressBar.svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t } from '../i18n';
  import { formatBytes, formatDateTime, formatEta, formatSpeed } from '../format';
  import type { TaskInfo } from '../api/types';

  function kindLabel(kind: string): string {
    return (t.tasks.kinds as Record<string, string>)[kind] ?? kind;
  }

  function statusLabel(task: TaskInfo): string {
    switch (task.status) {
      case 'done':
        return t.tasks.done;
      case 'failed':
        return t.tasks.failed;
      case 'cancelled':
        return t.tasks.cancelled;
      default:
        return t.tasks.running;
    }
  }

  function openTaskInstance(task: TaskInfo) {
    if (!task.instanceId) return;
    app.tasksPanelOpen = false;
    if (task.kind === 'launch') {
      router.navigate({ name: 'instance', id: task.instanceId, tab: 'logs' });
    } else {
      router.navigate({ name: 'instance', id: task.instanceId });
    }
  }
</script>

<Drawer
  bind:open={app.tasksPanelOpen}
  title={t.tasks.title}
  subtitle="{app.activeTasks.length} {t.tasks.active.toLowerCase()} · {app.recentTasks.length} {t.tasks.recent.toLowerCase()}"
  width={460}
>
  {#snippet children()}
    {#if app.activeTasks.length === 0 && app.recentTasks.length === 0}
      <div class="empty-tasks">
        <div class="empty-icon"><Activity size={24} /></div>
        <h3>{t.tasks.empty}</h3>
        <p class="muted">{t.tasks.emptyText}</p>
      </div>
    {:else}
      {#if app.activeTasks.length > 0}
        <h3 class="group-title">{t.tasks.active}</h3>
        <div class="task-list">
          {#each app.activeTasks as task (task.id)}
            {@const prog = app.progressFor(task.id)}
            {@const indeterminate = task.kind === 'launch' && (!prog || prog.stage === 'prepare')}
            <div class="task-card running stagger-item" style="--i:0">
              <div class="task-head">
                <span class="badge badge-accent">{kindLabel(task.kind)}</span>
                <span class="task-label">{task.label}</span>
                <button
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm"
                  onclick={() => app.cancelTask(task.id)}
                  aria-label="{t.tasks.cancel}: {task.label}"
                  title={t.tasks.cancel}
                >
                  <X size={15} />
                </button>
              </div>
              <ProgressBar value={prog?.fraction ?? 0} {indeterminate} />
              <div class="task-stats">
                {#if prog}
                  {#if indeterminate || prog.bytesTotal === 0 || prog.bytesDone >= prog.bytesTotal}
                    <span>{prog.label}</span>
                  {:else}
                    <span class="mono">{formatBytes(prog.bytesDone)} / {formatBytes(prog.bytesTotal)}</span>
                    {#if prog.bytesPerSec > 0}<span class="mono">{formatSpeed(prog.bytesPerSec)}</span>{/if}
                    {#if prog.etaSecs != null && prog.etaSecs > 0}
                      <span class="mono eta">{formatEta(prog.etaSecs)}</span>
                    {/if}
                  {/if}
                {:else}
                  <span>{t.tasks.running}…</span>
                {/if}
              </div>
              {#if prog && !indeterminate}
                <div class="task-sub">
                  <span class="pct">{Math.round((prog.fraction ?? 0) * 100)}%</span>
                  {#if prog.filesTotal > 0}
                    <span class="muted">
                      {t.tasks.files
                        .replace('{done}', String(prog.filesDone))
                        .replace('{total}', String(prog.filesTotal))}
                    </span>
                  {/if}
                </div>
                {#if prog.currentFile}
                  <p class="task-file mono" title={prog.currentFile}>{prog.currentFile}</p>
                {/if}
              {/if}
              {#if task.kind === 'launch' && task.instanceId}
                <button type="button" class="link-btn" onclick={() => openTaskInstance(task)}>
                  <Terminal size={13} /> {t.tasks.openConsole}
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}

      {#if app.recentTasks.length > 0}
        <h3 class="group-title">{t.tasks.recent}</h3>
        <div class="task-list">
          {#each app.recentTasks as task (task.id)}
            <div class="task-row">
              <span
                class="status-icon {task.status}"
                title={statusLabel(task)}>
                {#if task.status === 'done'}
                  <CheckCircle2 size={16} />
                {:else if task.status === 'failed'}
                  <XCircle size={16} />
                {:else}
                  <Ban size={16} />
                {/if}
              </span>
              <div class="task-row-copy">
                <p class="task-row-title">{task.label}</p>
                <p class="muted task-row-meta">
                  <span>{kindLabel(task.kind)}</span>
                  <span>·</span>
                  <span>{statusLabel(task)}</span>
                  {#if task.finishedAt}
                    <span>·</span>
                    <span class="inline-clock"><Clock size={11} /> {formatDateTime(task.finishedAt * 1000)}</span>
                  {/if}
                </p>
                {#if task.error}<p class="task-error">{task.error}</p>{/if}
              </div>
              {#if task.instanceId}
                <button
                  type="button"
                  class="btn btn-ghost btn-sm"
                  onclick={() => openTaskInstance(task)}
                  aria-label={t.common.open}
                >
                  {t.common.open}
                </button>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  {/snippet}
</Drawer>

<style>
  .group-title {
    font-size: 11px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--text-muted);
    margin: 4px 0 10px;
  }
  .group-title:not(:first-child) {
    margin-top: 24px;
  }
  .task-list {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .task-card {
    padding: 13px 14px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  .task-card.running {
    border-color: color-mix(in srgb, var(--accent) 35%, transparent);
    box-shadow: 0 10px 30px -20px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .task-head {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .task-label {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .task-stats {
    display: flex;
    align-items: center;
    gap: 12px;
    font-size: 12px;
    color: var(--text-2);
    flex-wrap: wrap;
  }
  .task-sub {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 11.5px;
  }
  .pct {
    font-weight: 700;
    color: var(--accent-2);
    font-variant-numeric: tabular-nums;
  }
  .mono {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
    font-variant-numeric: tabular-nums;
  }
  .eta {
    color: var(--gold);
  }
  .task-file {
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .link-btn {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    font-weight: 600;
    color: var(--accent-2);
  }
  .task-row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .status-icon {
    margin-top: 2px;
    flex: none;
    display: grid;
    place-items: center;
  }
  .status-icon.done {
    color: var(--success);
  }
  .status-icon.failed {
    color: var(--danger);
  }
  .status-icon.cancelled {
    color: var(--text-muted);
  }
  .task-row-copy {
    flex: 1;
    min-width: 0;
  }
  .task-row-title {
    font-weight: 600;
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  .task-row-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 5px;
    font-size: 11.5px;
    margin-top: 2px;
  }
  .inline-clock {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }
  .task-error {
    margin-top: 5px;
    font-size: 12px;
    color: var(--danger);
    overflow-wrap: anywhere;
  }
  .empty-tasks {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 8px;
    padding: 56px 20px;
  }
  .empty-icon {
    display: grid;
    place-items: center;
    width: 54px;
    height: 54px;
    border-radius: 16px;
    background: var(--accent-soft);
    color: var(--accent-2);
    margin-bottom: 4px;
  }
  .empty-tasks p {
    max-width: 260px;
    font-size: 13px;
  }
</style>
