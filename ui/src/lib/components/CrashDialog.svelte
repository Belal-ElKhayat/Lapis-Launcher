<script lang="ts">
  import { TriangleAlert, FileText, FolderOpen, ExternalLink, Lightbulb } from 'lucide-svelte';
  import Modal from './Modal.svelte';
  import { app } from '../stores/app.svelte';
  import { openDataFile, openInstanceFolder } from '../api/instances';
  import { t } from '../i18n';
  import { fmt } from '../format';

  const exit = $derived(app.lastExit);

  async function openCrashReport() {
    if (exit?.crashReportPath) await openDataFile(exit.crashReportPath).catch(() => {});
  }

  async function openLatestLog() {
    if (exit?.latestLogPath) await openDataFile(exit.latestLogPath).catch(() => {});
  }

  async function openFolder() {
    if (exit?.instanceId) await openInstanceFolder(exit.instanceId).catch(() => {});
  }
</script>

<Modal bind:open={app.crashDialogOpen} title={t.crash.title} size="lg">
  {#snippet children()}
    {#if exit}
      <div class="crash-head">
        <div class="crash-icon"><TriangleAlert size={22} /></div>
        <div>
          {#if exit.analysis}
            <h3 class="crash-title">{exit.analysis.title}</h3>
            <p class="muted crash-explain">{exit.analysis.explanation}</p>
          {:else}
            <h3 class="crash-title">{t.crash.title}</h3>
            <p class="muted crash-explain">
              {fmt(t.toasts.gameExitError, { code: exit.exitCode ?? '?' })}
            </p>
          {/if}
          <div class="crash-badges">
            {#if exit.exitCode != null}
              <span class="badge badge-danger">{fmt(t.crash.exitCode, { code: exit.exitCode })}</span>
            {/if}
            <span class="badge">{exit.instanceId}</span>
          </div>
        </div>
      </div>

      {#if exit.analysis && exit.analysis.suggestions.length > 0}
        <section class="crash-section">
          <h4><Lightbulb size={15} /> {t.crash.suggestions}</h4>
          <ul class="suggestions">
            {#each exit.analysis.suggestions as tip}
              <li>{tip}</li>
            {/each}
          </ul>
        </section>
      {/if}

      {#if exit.analysis && exit.analysis.logExcerpt.length > 0}
        <section class="crash-section">
          <h4><FileText size={15} /> {t.crash.excerpt}</h4>
          <pre class="excerpt">{exit.analysis.logExcerpt.join('\n')}</pre>
        </section>
      {/if}
    {/if}
  {/snippet}

  {#snippet footer()}
    {#if exit?.instanceId}
      <button type="button" class="btn btn-ghost" onclick={openFolder}>
        <FolderOpen size={15} /> {t.crash.openInstanceFolder}
      </button>
    {/if}
    {#if exit?.latestLogPath}
      <button type="button" class="btn btn-secondary" onclick={openLatestLog}>
        <ExternalLink size={15} /> {t.crash.openLatestLog}
      </button>
    {/if}
    {#if exit?.crashReportPath}
      <button type="button" class="btn btn-primary" onclick={openCrashReport}>
        <FileText size={15} /> {t.crash.openCrashReport}
      </button>
    {:else}
      <button type="button" class="btn btn-secondary" onclick={() => (app.crashDialogOpen = false)}>
        {t.crash.dismiss}
      </button>
    {/if}
  {/snippet}
</Modal>

<style>
  .crash-head {
    display: flex;
    gap: 14px;
    align-items: flex-start;
    margin-bottom: 18px;
  }
  .crash-icon {
    flex: none;
    width: 46px;
    height: 46px;
    display: grid;
    place-items: center;
    border-radius: 14px;
    background: var(--danger-soft);
    color: var(--danger);
    border: 1px solid color-mix(in srgb, var(--danger) 30%, transparent);
  }
  .crash-title {
    font-size: 17px;
    margin-bottom: 4px;
  }
  .crash-explain {
    font-size: 13.5px;
    line-height: 1.55;
  }
  .crash-badges {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
  }
  .crash-section {
    margin-top: 16px;
  }
  .crash-section h4 {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
    margin-bottom: 8px;
  }
  .suggestions {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .suggestions li {
    position: relative;
    padding: 9px 12px 9px 30px;
    background: var(--surface-inset);
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
    font-size: 13px;
    color: var(--text-2);
    line-height: 1.45;
  }
  .suggestions li::before {
    content: '';
    position: absolute;
    left: 13px;
    top: 15px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--gold);
  }
  .excerpt {
    margin: 0;
    padding: 12px 14px;
    max-height: 190px;
    overflow: auto;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
    line-height: 1.55;
    color: var(--text-2);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
