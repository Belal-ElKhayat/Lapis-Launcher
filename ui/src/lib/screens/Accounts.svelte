<script lang="ts">
  import {
    UserRound,
    ShieldCheck,
    Lock,
    Copy,
    Check,
    RefreshCw,
    Trash2,
    Pencil,
    Image as ImageIcon,
    LogIn,
    ExternalLink,
    ShieldAlert,
    Loader2,
    X,
    Plus,
    FlaskConical,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { t, fmt } from '../i18n';
  import { copyText, pickFile } from '../api/ipc';
  import * as accountsApi from '../api/accounts';
  import { openExternal } from '../api/instances';
  import type { Account, DeviceCodeInfo } from '../api/types';
  import { toasts } from '../stores/toasts.svelte';
  import {
    errorDetails,
    errorMessage,
    formatDate,
    timeAgo,
  } from '../format';
  import Avatar from '../components/Avatar.svelte';
  import Modal from '../components/Modal.svelte';
  import Switch from '../components/Switch.svelte';
  import EmptyState from '../components/EmptyState.svelte';

  const warnings = $derived(
    app.offlineWarnings.length >= 4
      ? app.offlineWarnings
      : [
          t.accounts.warnings.online,
          t.accounts.warnings.identity,
          t.accounts.warnings.services,
          t.accounts.warnings.support,
        ]
  );
  const warningsText = $derived(warnings.join('\n'));

  // ---- Microsoft device-code flow ----
  let deviceOpen = $state(false);
  let deviceLoading = $state(false);
  let deviceInfo = $state<DeviceCodeInfo | null>(null);
  let deviceError = $state<string | null>(null);
  let deviceAccount = $state<Account | null>(null);
  let codeCopied = $state(false);
  let pollToken = 0;

  const sleep = (ms: number) => new Promise<void>((r) => setTimeout(r, ms));

  function openMsFlow() {
    if (!app.msConfigured) return;
    deviceOpen = true;
    deviceLoading = true;
    deviceError = null;
    deviceInfo = null;
    deviceAccount = null;
    codeCopied = false;
    pollToken += 1;
    const myToken = pollToken;
    void (async () => {
      try {
        const info = await accountsApi.msLoginStart();
        if (pollToken !== myToken) return;
        deviceInfo = info;
        deviceLoading = false;
        void pollLoop(info.deviceCode, Math.max(2, info.interval), myToken, info.expiresIn);
      } catch (e) {
        if (pollToken !== myToken) return;
        deviceError = `${t.accounts.deviceStartError}: ${errorMessage(e)}`;
        deviceLoading = false;
      }
    })();
  }

  async function pollLoop(code: string, intervalSecs: number, token: number, expiresIn: number) {
    let secs = intervalSecs;
    const deadline = Date.now() + Math.max(60, expiresIn) * 1000;
    while (deviceOpen && pollToken === token) {
      await sleep(secs * 1000);
      if (!deviceOpen || pollToken !== token) return;
      if (Date.now() > deadline) {
        deviceError = t.accounts.deviceExpired;
        return;
      }
      try {
        const status = await accountsApi.msLoginPoll(code);
        if (pollToken !== token) return;
        if (status.status === 'complete') {
          deviceAccount = status.account;
          await app.refreshAccounts();
          app.setActiveAccount(status.account.id);
          toasts.success(fmt(t.accounts.accountAdded, { name: status.account.username }));
          setTimeout(() => {
            if (pollToken === token) closeDeviceFlow();
          }, 1200);
          return;
        }
        if (status.status === 'slowDown') secs += 5;
      } catch (e) {
        if (pollToken !== token) return;
        const codeStr = (e as { code?: string }).code ?? '';
        if (codeStr === 'network' || codeStr === 'timeout') continue;
        deviceError = errorMessage(e);
        return;
      }
    }
  }

  function closeDeviceFlow() {
    pollToken += 1;
    deviceOpen = false;
    deviceLoading = false;
    deviceInfo = null;
    deviceError = null;
    deviceAccount = null;
  }

  async function copyCode() {
    if (!deviceInfo) return;
    const ok = await copyText(deviceInfo.userCode);
    if (ok) {
      codeCopied = true;
      setTimeout(() => (codeCopied = false), 1800);
    }
  }

  async function openSignInPage() {
    if (!deviceInfo) return;
    await openExternal(deviceInfo.verificationUri).catch((e) => {
      toasts.error(t.common.error, errorMessage(e));
    });
  }

  // ---- Offline add flow ----
  let offlineOpen = $state(false);
  let offlineName = $state('');
  let offlineUnderstand = $state(false);
  let offlineSkinPath = $state<string | null>(null);
  let offlineError = $state<string | null>(null);
  let offlineSaving = $state(false);

  const offlineNameValid = $derived(/^[A-Za-z0-9_]{3,16}$/.test(offlineName));
  const offlineNameShowError = $derived(offlineName.length > 0 && !offlineNameValid);

  function openOfflineFlow() {
    offlineName = '';
    offlineUnderstand = false;
    offlineSkinPath = null;
    offlineError = null;
    offlineOpen = true;
  }

  async function chooseSkinFile(): Promise<string | null> {
    return pickFile({
      title: t.accounts.offlineSkinTitle,
      filters: [{ name: 'PNG image', extensions: ['png'] }],
    });
  }

  async function pickOfflineSkin() {
    const path = await chooseSkinFile();
    if (path) offlineSkinPath = path;
  }

  async function submitOffline() {
    if (!offlineNameValid || !offlineUnderstand || offlineSaving) return;
    offlineSaving = true;
    offlineError = null;
    try {
      let acc = await accountsApi.addOfflineAccount(offlineName.trim());
      if (offlineSkinPath) {
        try {
          acc = await accountsApi.setOfflineSkin(acc.id, offlineSkinPath);
        } catch {
          /* the account exists; the skin can be set again later */
        }
      }
      await app.refreshAccounts();
      toasts.success(fmt(t.accounts.offlineAdded, { name: acc.username }));
      offlineOpen = false;
    } catch (e) {
      offlineError = errorMessage(e);
    } finally {
      offlineSaving = false;
    }
  }

  // ---- Rename / skin / remove ----
  let renameTarget = $state<Account | null>(null);
  let renameValue = $state('');
  let renameOpen = $state(false);
  let renameError = $state<string | null>(null);
  let renameSaving = $state(false);

  function openRename(acc: Account) {
    renameTarget = acc;
    renameValue = acc.username;
    renameError = null;
    renameOpen = true;
  }

  async function submitRename() {
    if (!renameTarget || renameSaving) return;
    if (!/^[A-Za-z0-9_]{3,16}$/.test(renameValue.trim())) {
      renameError = t.accounts.offlineUsernameHint;
      return;
    }
    renameSaving = true;
    renameError = null;
    try {
      const updated = await accountsApi.renameOfflineAccount(renameTarget.id, renameValue.trim());
      await app.refreshAccounts();
      toasts.success(fmt(t.accounts.renamed, { name: updated.username }));
      renameOpen = false;
    } catch (e) {
      renameError = errorMessage(e);
    } finally {
      renameSaving = false;
    }
  }

  let skinTarget = $state<Account | null>(null);
  let skinOpen = $state(false);
  let skinSaving = $state(false);

  function openSkin(acc: Account) {
    skinTarget = acc;
    skinOpen = true;
  }

  async function submitSkin(path: string | null) {
    if (!skinTarget || skinSaving) return;
    skinSaving = true;
    try {
      await accountsApi.setOfflineSkin(skinTarget.id, path);
      await app.refreshAccounts();
      toasts.success(t.accounts.skinned);
      skinOpen = false;
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      skinSaving = false;
    }
  }

  async function pickSkinForTarget() {
    const path = await chooseSkinFile();
    if (path) await submitSkin(path);
  }

  let removeTarget = $state<Account | null>(null);
  let removeOpen = $state(false);
  let removing = $state(false);

  function askRemove(acc: Account) {
    removeTarget = acc;
    removeOpen = true;
  }

  async function confirmRemove() {
    if (!removeTarget || removing) return;
    removing = true;
    const id = removeTarget.id;
    try {
      await accountsApi.removeAccount(id);
      await app.refreshAccounts();
      toasts.info(t.accounts.accountRemoved);
      removeOpen = false;
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      removing = false;
    }
  }

  let refreshingId = $state<string | null>(null);

  async function refresh(acc: Account) {
    refreshingId = acc.id;
    try {
      await accountsApi.refreshAccount(acc.id);
      await app.refreshAccounts();
      toasts.success(t.accounts.refreshed);
    } catch (e) {
      toasts.error(t.common.error, errorMessage(e), errorDetails(e));
    } finally {
      refreshingId = null;
    }
  }

  function useAccount(acc: Account) {
    app.setActiveAccount(acc.id);
    toasts.success(fmt(t.accounts.switching, { name: acc.username }));
  }
</script>

<div class="screen">
  <div class="screen-inner">
    <header class="screen-header">
      <div>
        <h1>{t.accounts.title}</h1>
        <p class="muted acc-sub">{t.accounts.subtitle}</p>
      </div>
    </header>

    {#if app.devOfflineUnlock}
      <div class="dev-banner" role="status">
        <FlaskConical size={15} />
        <span>{t.accounts.devOfflineUnlock}</span>
      </div>
    {/if}

    <div class="acc-layout">
      <section class="acc-list" aria-label={t.accounts.title}>
        {#if app.accounts.length === 0}
          <EmptyState icon={UserRound} title={t.home.noAccount} text={t.accounts.addMicrosoftText} />
        {:else}
          {#each app.accounts as acc, i (acc.id)}
            {@const isActive = app.activeAccountId === acc.id}
            <article class="acc-card card stagger-item" class:active={isActive} style="--i:{i}">
              <div class="acc-main">
                <Avatar account={acc} size={54} />
                <div class="acc-info">
                  <div class="acc-name-line">
                    <h3>{acc.username}</h3>
                    {#if acc.kind === 'microsoft'}
                      <span class="badge badge-accent">Microsoft</span>
                      {#if acc.ownsGame && acc.verifiedAt}
                        <span class="badge badge-success"><ShieldCheck size={12} /> {t.accounts.ownsGame}</span>
                      {:else}
                        <span class="badge badge-warning">{t.accounts.notVerified}</span>
                      {/if}
                    {:else}
                      <span class="badge badge-gold offline-badge" title={warningsText}>
                        <ShieldAlert size={12} /> {t.accounts.offlineBadge}
                      </span>
                    {/if}
                    {#if isActive}<span class="badge active-badge">{t.accounts.active}</span>{/if}
                  </div>
                  <p class="muted acc-meta">
                    {#if acc.kind === 'microsoft'}
                      {acc.verifiedAt ? fmt(t.accounts.verifiedAt, { when: timeAgo(acc.verifiedAt) }) : t.accounts.notVerified}
                    {:else}
                      {t.accounts.warnings.online}
                    {/if}
                  </p>
                  <p class="muted acc-meta">
                    {#if acc.kind === 'microsoft'}
                      UUID <span class="mono">{acc.uuid}</span> · {t.accounts.addedOn ?? ''} {formatDate(acc.createdAt)}
                    {:else}
                      UUID <span class="mono">{acc.uuid}</span> · {t.accounts.offlineId}
                    {/if}
                  </p>
                  {#if acc.kind === 'offline'}
                    <details class="acc-warnings">
                      <summary>{t.accounts.offlineLimitsTitle}</summary>
                      <ul>
                        {#each warnings as w}<li>{w}</li>{/each}
                      </ul>
                    </details>
                  {/if}
                </div>
              </div>
              <div class="acc-actions">
                {#if !isActive}
                  <button type="button" class="btn btn-primary btn-sm" onclick={() => useAccount(acc)}>
                    <Check size={14} /> {t.accounts.setActive}
                  </button>
                {/if}
                {#if acc.kind === 'microsoft'}
                  <button type="button" class="btn btn-secondary btn-sm" onclick={() => refresh(acc)} disabled={refreshingId === acc.id}>
                    <RefreshCw size={14} class={refreshingId === acc.id ? 'spin' : ''} /> {t.accounts.refresh}
                  </button>
                {:else}
                  <button type="button" class="btn btn-secondary btn-sm" onclick={() => openRename(acc)}>
                    <Pencil size={14} /> {t.common.rename}
                  </button>
                  <button type="button" class="btn btn-secondary btn-sm" onclick={() => openSkin(acc)}>
                    <ImageIcon size={14} /> {t.accounts.offlineSkin}
                  </button>
                {/if}
                <button
                  type="button"
                  class="btn btn-ghost btn-icon btn-sm remove-acc"
                  onclick={() => askRemove(acc)}
                  aria-label="{t.common.remove} {acc.username}"
                  title={t.common.remove}
                >
                  <Trash2 size={15} />
                </button>
              </div>
            </article>
          {/each}
        {/if}
      </section>

      <aside class="acc-side">
        <section class="card add-card">
          <div class="add-head">
            <span class="add-icon ms"><LogIn size={20} /></span>
            <div>
              <h3>{t.accounts.addMicrosoft}</h3>
              <p class="muted add-text">{t.accounts.addMicrosoftText}</p>
            </div>
          </div>
          {#if app.msConfigured}
            <button type="button" class="btn btn-primary add-btn" onclick={openMsFlow}>
              <LogIn size={16} /> {t.accounts.signIn}
            </button>
          {:else}
            <div class="not-configured">
              <p class="nc-title"><ShieldAlert size={15} /> {t.accounts.msNotConfigured}</p>
              <p class="muted nc-text">{t.accounts.msNotConfiguredText}</p>
            </div>
            <button type="button" class="btn btn-secondary add-btn" disabled>
              <LogIn size={16} /> {t.accounts.signIn}
            </button>
          {/if}
        </section>

        <section class="card add-card" class:locked={!app.offlineUnlocked}>
          <div class="add-head">
            <span class="add-icon offline"><UserRound size={20} /></span>
            <div>
              <h3>{t.accounts.addOffline}</h3>
              <p class="muted add-text">{t.accounts.addOfflineText}</p>
            </div>
          </div>
          {#if app.offlineUnlocked}
            <p class="unlocked-note">
              <ShieldCheck size={14} />
              {app.offlineVerifiedAt ? fmt(t.accounts.offlineUnlockedAt, { when: timeAgo(app.offlineVerifiedAt) }) : t.accounts.ownsGame}
            </p>
            <button type="button" class="btn btn-gold add-btn" onclick={openOfflineFlow}>
              <Plus size={16} /> {t.accounts.offlineAdd}
            </button>
          {:else}
            <div class="locked-box">
              <p class="locked-title"><Lock size={15} /> {t.accounts.offlineLocked}</p>
              <p class="muted nc-text">{t.accounts.offlineLockedText}</p>
              <button type="button" class="btn btn-outline btn-sm" onclick={openMsFlow} disabled={!app.msConfigured}>
                {t.accounts.addMicrosoft}
              </button>
            </div>
          {/if}
        </section>

        <section class="card policy-card">
          <p class="eyebrow">{t.accounts.offlineWarningsTitle}</p>
          <ul class="policy-list">
            {#each warnings as w}<li>{w}</li>{/each}
          </ul>
        </section>
      </aside>
    </div>
  </div>
</div>

<!-- Device code modal -->
<Modal bind:open={deviceOpen} title={t.accounts.deviceTitle} onClose={closeDeviceFlow} size="md">
  {#snippet children()}
    {#if deviceAccount}
      <div class="device-success">
        <div class="success-ring"><Check size={28} /></div>
        <h3>{fmt(t.accounts.deviceSuccess, { name: deviceAccount.username })}</h3>
        <p class="muted">{t.accounts.ownsGame}</p>
      </div>
    {:else if deviceError}
      <div class="device-error">
        <ShieldAlert size={24} />
        <p>{deviceError}</p>
        <button type="button" class="btn btn-secondary" onclick={() => ((deviceOpen = false), openMsFlow())}>
          {t.common.retry}
        </button>
      </div>
    {:else if deviceLoading || !deviceInfo}
      <div class="device-loading">
        <Loader2 size={22} class="spin" />
        <p class="muted">{t.common.loading}</p>
      </div>
    {:else}
      <p class="device-step">{t.accounts.deviceStep1}</p>
      <div class="code-box">
        <code class="device-code" aria-label="{t.accounts.deviceCode}: {deviceInfo.userCode}">{deviceInfo.userCode}</code>
        <button type="button" class="btn btn-secondary btn-sm copy-code" onclick={copyCode}>
          {#if codeCopied}<Check size={15} /> {t.common.copied}{:else}<Copy size={15} /> {t.common.copy}{/if}
        </button>
      </div>
      <button type="button" class="btn btn-primary device-open-btn" onclick={openSignInPage}>
        <ExternalLink size={15} /> {t.accounts.deviceOpen}
      </button>
      <p class="muted device-uri">{deviceInfo.verificationUri}</p>
      <div class="device-wait">
        <Loader2 size={15} class="spin" />
        <span>{t.accounts.deviceWaiting}</span>
      </div>
      <p class="muted device-hint">{t.accounts.deviceHint}</p>
    {/if}
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={closeDeviceFlow}>
      {deviceAccount ? t.common.close : t.accounts.deviceCancel}
    </button>
  {/snippet}
</Modal>

<!-- Add offline modal -->
<Modal bind:open={offlineOpen} title={t.accounts.offlineTitle} size="md">
  {#snippet children()}
    <div class="offline-form">
      <div class="warn-panel">
        <p class="warn-title"><ShieldAlert size={16} /> {t.accounts.offlineWarningsTitle}</p>
        <ul class="warn-list">
          {#each warnings as w, i}
            <li><span class="warn-num">{i + 1}</span><span>{w}</span></li>
          {/each}
        </ul>
      </div>
      <label class="field">
        <span class="field-label">{t.accounts.offlineUsername}</span>
        <input
          class="input"
          class:invalid={offlineNameShowError}
          type="text"
          maxlength="16"
          placeholder="Steve"
          bind:value={offlineName}
          spellcheck="false"
          autocomplete="off"
        />
        <span class="field-hint" class:err={offlineNameShowError}>{t.accounts.offlineUsernameHint}</span>
      </label>
      <div class="field">
        <span class="field-label">{t.accounts.offlineSkin}</span>
        <div class="skin-row">
          {#if offlineSkinPath}
            <span class="skin-chosen mono">{offlineSkinPath.split(/[\\/]/).pop()}</span>
            <button type="button" class="btn btn-ghost btn-sm" onclick={() => (offlineSkinPath = null)}>{t.common.clear}</button>
          {:else}
            <span class="muted skin-none">{t.accounts.offlineSkinNone}</span>
            <button type="button" class="btn btn-secondary btn-sm" onclick={pickOfflineSkin}>
              <ImageIcon size={14} /> {t.accounts.offlineChooseSkin}
            </button>
          {/if}
        </div>
        <span class="field-hint">{t.accounts.skinNote}</span>
      </div>
      <label class="understand">
        <Switch bind:checked={offlineUnderstand} label={t.accounts.offlineUnderstand} />
        <span>{t.accounts.offlineUnderstand}</span>
      </label>
      {#if offlineError}<p class="form-error">{offlineError}</p>{/if}
    </div>
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={() => (offlineOpen = false)}>{t.common.cancel}</button>
    <button
      type="button"
      class="btn btn-gold"
      disabled={!offlineNameValid || !offlineUnderstand || offlineSaving}
      onclick={submitOffline}
    >
      <Plus size={15} /> {offlineSaving ? t.common.loading : t.accounts.offlineAdd}
    </button>
  {/snippet}
</Modal>

<!-- Rename modal -->
<Modal bind:open={renameOpen} title={t.accounts.renameTitle} size="sm">
  {#snippet children()}
    <div class="offline-form">
      <p class="muted">{t.accounts.renameText}</p>
      <label class="field">
        <span class="field-label">{t.accounts.renameLabel}</span>
        <input class="input" type="text" maxlength="16" bind:value={renameValue} spellcheck="false" autocomplete="off" />
      </label>
      {#if renameError}<p class="form-error">{renameError}</p>{/if}
    </div>
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={() => (renameOpen = false)}>{t.common.cancel}</button>
    <button type="button" class="btn btn-primary" onclick={submitRename} disabled={renameSaving}>{t.common.rename}</button>
  {/snippet}
</Modal>

<!-- Skin modal -->
<Modal bind:open={skinOpen} title={t.accounts.offlineSkinTitle} size="sm">
  {#snippet children()}
    <div class="offline-form">
      <p class="muted">{t.accounts.skinNote}</p>
      {#if skinTarget?.skinPath}
        <p class="skin-chosen mono">{skinTarget.skinPath.split(/[\\/]/).pop()}</p>
      {:else}
        <p class="muted skin-none">{t.accounts.offlineSkinNone}</p>
      {/if}
    </div>
  {/snippet}
  {#snippet footer()}
    {#if skinTarget?.skinPath}
      <button type="button" class="btn btn-ghost" onclick={() => submitSkin(null)} disabled={skinSaving}>
        <X size={14} /> {t.common.clear}
      </button>
    {/if}
    <button type="button" class="btn btn-primary" onclick={pickSkinForTarget} disabled={skinSaving}>
      <ImageIcon size={15} /> {t.accounts.offlineChooseSkin}
    </button>
  {/snippet}
</Modal>

<!-- Remove modal -->
<Modal bind:open={removeOpen} title={fmt(t.accounts.removeTitle, { name: removeTarget?.username ?? '' })} size="sm">
  {#snippet children()}
    <p class="text-2">{t.accounts.removeText}</p>
  {/snippet}
  {#snippet footer()}
    <button type="button" class="btn btn-secondary" onclick={() => (removeOpen = false)}>{t.common.cancel}</button>
    <button type="button" class="btn btn-danger" onclick={confirmRemove} disabled={removing}>
      <Trash2 size={15} /> {removing ? t.common.loading : t.common.remove}
    </button>
  {/snippet}
</Modal>

<style>
  .acc-sub {
    margin-top: 4px;
  }
  .dev-banner {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 16px;
    padding: 9px 13px;
    border-radius: var(--radius-sm);
    border: 1px dashed color-mix(in srgb, var(--gold) 55%, transparent);
    background: var(--gold-soft);
    color: var(--gold-2);
    font-size: 12.5px;
    font-weight: 600;
  }
  .acc-layout {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 340px;
    gap: 20px;
    align-items: start;
  }
  .acc-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
  }
  .acc-card {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    transition:
      border-color var(--dur-base) var(--ease-out),
      box-shadow var(--dur-base) var(--ease-out);
  }
  .acc-card.active {
    border-color: color-mix(in srgb, var(--accent) 55%, transparent);
    box-shadow:
      0 0 0 3px var(--accent-soft),
      var(--shadow-1);
  }
  .acc-main {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .acc-info {
    min-width: 0;
    flex: 1;
  }
  .acc-name-line {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 7px;
  }
  .acc-name-line h3 {
    font-size: 17px;
    margin-right: 2px;
    overflow-wrap: anywhere;
  }
  .active-badge {
    background: var(--accent);
    color: var(--accent-contrast);
    border-color: transparent;
  }
  .offline-badge {
    cursor: help;
  }
  .acc-meta {
    font-size: 12.5px;
    margin-top: 5px;
    line-height: 1.45;
  }
  .mono {
    font-family: ui-monospace, 'Cascadia Code', Consolas, monospace;
    font-size: 11.5px;
  }
  .acc-warnings {
    margin-top: 8px;
    font-size: 12px;
    color: var(--text-2);
  }
  .acc-warnings summary {
    cursor: pointer;
    color: var(--gold);
    font-weight: 600;
    width: fit-content;
    list-style: none;
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .acc-warnings summary::before {
    content: '+';
    font-weight: 700;
  }
  .acc-warnings[open] summary::before {
    content: '–';
  }
  .acc-warnings summary:focus-visible {
    outline: 2px solid var(--accent-2);
    outline-offset: 2px;
    border-radius: 4px;
  }
  .acc-warnings ul {
    margin: 8px 0 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    line-height: 1.5;
  }
  .acc-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 12px;
    border-top: 1px solid var(--border);
  }
  .remove-acc {
    margin-left: auto;
    color: var(--text-muted);
  }
  .remove-acc:hover {
    color: var(--danger) !important;
    background: var(--danger-soft) !important;
  }
  .acc-side {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .add-card {
    padding: 18px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .add-card.locked {
    opacity: 0.92;
  }
  .add-head {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  .add-head h3 {
    font-size: 15px;
  }
  .add-text {
    font-size: 12.5px;
    line-height: 1.45;
    margin-top: 3px;
  }
  .add-icon {
    width: 42px;
    height: 42px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 13px;
  }
  .add-icon.ms {
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .add-icon.offline {
    background: var(--gold-soft);
    color: var(--gold);
  }
  .add-btn {
    width: 100%;
    height: 40px;
  }
  .not-configured,
  .locked-box {
    display: flex;
    flex-direction: column;
    gap: 7px;
    padding: 11px 12px;
    border-radius: var(--radius-sm);
    background: var(--warning-soft);
    border: 1px solid color-mix(in srgb, var(--warning) 25%, transparent);
  }
  .locked-box {
    background: var(--surface-inset);
    border-color: var(--border);
  }
  .nc-title,
  .locked-title {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-weight: 600;
    font-size: 12.5px;
    color: var(--warning);
  }
  .locked-title {
    color: var(--text-2);
  }
  .nc-text {
    font-size: 12px;
    line-height: 1.5;
  }
  .locked-box .btn {
    align-self: flex-start;
    margin-top: 3px;
  }
  .unlocked-note {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--success);
    font-weight: 500;
  }
  .policy-card {
    padding: 16px 18px;
  }
  .policy-list {
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 9px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--text-2);
  }
  .policy-list li {
    position: relative;
    padding-left: 15px;
  }
  .policy-list li::before {
    content: '';
    position: absolute;
    left: 0;
    top: 7px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--gold);
  }

  /* Device modal */
  .device-loading,
  .device-error,
  .device-success {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 10px;
    padding: 22px 10px;
  }
  .device-error {
    color: var(--danger);
  }
  .device-error p {
    color: var(--text-2);
    font-size: 13px;
    line-height: 1.5;
  }
  .success-ring {
    width: 62px;
    height: 62px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--success-soft);
    color: var(--success);
    border: 1px solid color-mix(in srgb, var(--success) 40%, transparent);
    animation: pop-in var(--dur-slow) var(--ease-spring) both;
  }
  .device-success h3 {
    font-size: 17px;
  }
  .device-step {
    font-size: 13.5px;
    color: var(--text-2);
    margin-bottom: 10px;
  }
  .code-box {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px;
    border-radius: var(--radius-md);
    background: var(--surface-inset);
    border: 1px dashed var(--border-strong);
  }
  .device-code {
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 700;
    letter-spacing: 0.14em;
    color: var(--text);
    user-select: all;
  }
  .device-open-btn {
    width: 100%;
    margin-top: 14px;
    height: 42px;
  }
  .device-uri {
    text-align: center;
    font-size: 12px;
    margin-top: 8px;
  }
  .device-wait {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 9px;
    margin-top: 18px;
    padding: 11px;
    border-radius: var(--radius-sm);
    background: var(--accent-soft);
    color: var(--accent-2);
    font-size: 13px;
    font-weight: 500;
  }
  .device-hint {
    text-align: center;
    font-size: 12px;
    margin-top: 10px;
  }

  /* Offline modal */
  .offline-form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .warn-panel {
    padding: 14px 15px;
    border-radius: var(--radius-md);
    background: linear-gradient(180deg, var(--gold-soft), transparent), var(--surface-1);
    border: 1px solid color-mix(in srgb, var(--gold) 30%, transparent);
  }
  .warn-title {
    display: flex;
    align-items: center;
    gap: 7px;
    font-weight: 600;
    font-size: 13px;
    color: var(--gold-2);
    margin-bottom: 9px;
  }
  .warn-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-2);
  }
  .warn-list li {
    display: flex;
    gap: 9px;
    align-items: flex-start;
  }
  .warn-num {
    flex: none;
    width: 18px;
    height: 18px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--gold-soft);
    color: var(--gold);
    font-size: 10.5px;
    font-weight: 700;
    margin-top: 1px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .field-label {
    font-size: 12px;
    font-weight: 600;
    color: var(--text-2);
  }
  .field-hint {
    font-size: 11.5px;
    color: var(--text-muted);
  }
  .field-hint.err {
    color: var(--warning);
  }
  .input.invalid {
    border-color: var(--warning);
    box-shadow: 0 0 0 3px var(--warning-soft);
  }
  .skin-row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding: 9px 11px;
    border-radius: var(--radius-sm);
    background: var(--surface-inset);
    border: 1px solid var(--border);
  }
  .skin-none {
    font-size: 12.5px;
    flex: 1;
  }
  .skin-chosen {
    flex: 1;
    overflow-wrap: anywhere;
    color: var(--text);
  }
  .understand {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
  }
  .form-error {
    font-size: 12.5px;
    color: var(--danger);
  }
  @media (max-width: 1000px) {
    .acc-layout {
      grid-template-columns: 1fr;
    }
  }
</style>
