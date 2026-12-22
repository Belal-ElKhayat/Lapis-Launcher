<script lang="ts">
  import {
    House,
    LibraryBig,
    Compass,
    UserRound,
    Settings,
    Plus,
    Activity,
  } from 'lucide-svelte';
  import Gem from './Gem.svelte';
  import Avatar from './Avatar.svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t } from '../i18n';

  const nav = [
    { name: 'home', label: t.nav.home, icon: House },
    { name: 'library', label: t.nav.library, icon: LibraryBig },
    { name: 'discover', label: t.nav.discover, icon: Compass },
    { name: 'accounts', label: t.nav.accounts, icon: UserRound },
    { name: 'settings', label: t.nav.settings, icon: Settings },
  ] as const;

  function isActive(name: string): boolean {
    const current = router.route.name;
    if (current === name) return true;
    if (name === 'library' && current === 'instance') return true;
    if (name === 'home' && current === 'create') return false;
    return false;
  }

  const activeCount = $derived(app.activeTasks.length);
  const accountKindLabel = $derived.by(() => {
    const acc = app.activeAccount;
    if (!acc) return t.home.noAccount;
    return acc.kind === 'offline' ? t.accounts.offlineBadge : 'Microsoft';
  });
</script>

<aside class="sidebar" aria-label={t.nav.shortcuts}>
  <a class="brand" href="#/home" aria-label={app.displayName}>
    <Gem size={34} shimmer />
    <span class="brand-text label">
      <span class="brand-name">Lapis</span>
      <span class="brand-sub">Launcher</span>
    </span>
  </a>

  <button
    type="button"
    class="btn btn-primary new-btn"
    onclick={() => router.navigate({ name: 'create' })}
    title={t.nav.newInstance}
  >
    <Plus size={17} />
    <span class="label">{t.nav.newInstance}</span>
  </button>

  <nav class="nav" aria-label="Main">
    {#each nav as item (item.name)}
      <a
        class="nav-item"
        class:active={isActive(item.name)}
        href="#/{item.name}"
        aria-current={isActive(item.name) ? 'page' : undefined}
        title={item.label}
      >
        <span class="nav-icon"><item.icon size={18} /></span>
        <span class="label nav-label">{item.label}</span>
        {#if item.name === 'library' && app.instances.length > 0}
          <span class="nav-count label">{app.instances.length}</span>
        {/if}
      </a>
    {/each}
  </nav>

  <div class="spacer"></div>

  <button
    type="button"
    class="side-row tasks-btn"
    class:busy={activeCount > 0}
    onclick={() => (app.tasksPanelOpen = true)}
    title={t.nav.tasks}
  >
    <span class="nav-icon"><Activity size={18} /></span>
    <span class="label nav-label">{t.nav.tasks}</span>
    {#if activeCount > 0}
      <span class="tasks-count">{activeCount}</span>
    {/if}
  </button>

  <a class="side-row account-chip" href="#/accounts" title={t.accounts.title}>
    <Avatar account={app.activeAccount} size={34} />
    <span class="label account-copy">
      <span class="account-name">{app.activeAccount?.username ?? t.home.noAccount}</span>
      <span class="account-kind" class:offline={app.activeAccount?.kind === 'offline'}>
        {accountKindLabel}
      </span>
    </span>
  </a>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-w);
    flex: none;
    height: 100%;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 18px 12px 14px;
    background: linear-gradient(180deg, color-mix(in srgb, var(--surface-0) 92%, transparent), var(--surface-0));
    border-right: 1px solid var(--border);
    position: relative;
    z-index: 5;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px 14px;
    text-decoration: none;
    color: var(--text);
  }
  .brand:hover {
    text-decoration: none;
  }
  .brand-text {
    display: flex;
    flex-direction: column;
    line-height: 1.05;
    min-width: 0;
  }
  .brand-name {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 18px;
    letter-spacing: -0.02em;
  }
  .brand-sub {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--gold);
  }
  .new-btn {
    height: 38px;
    margin-bottom: 10px;
    border-radius: var(--radius-md);
    justify-content: flex-start;
    padding: 0 12px;
    gap: 8px;
  }
  .nav {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .nav-item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    height: 40px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
    font-weight: 500;
    font-size: 13.5px;
    text-decoration: none;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .nav-item:hover {
    background: var(--surface-2);
    color: var(--text);
    text-decoration: none;
  }
  .nav-item::before {
    content: '';
    position: absolute;
    left: -12px;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--gold);
    transform: scaleY(0);
    transition: transform var(--dur-base) var(--ease-spring);
  }
  .nav-item.active {
    background: var(--accent-soft);
    color: var(--text);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 24%, transparent);
  }
  .nav-item.active::before {
    transform: scaleY(1);
  }
  .nav-item.active .nav-icon {
    color: var(--accent-2);
  }
  .nav-icon {
    display: grid;
    place-items: center;
    width: 22px;
    flex: none;
    transition: transform var(--dur-base) var(--ease-spring);
  }
  .nav-item:hover .nav-icon {
    transform: translateY(-1px) scale(1.06);
  }
  .nav-label {
    flex: 1;
    white-space: nowrap;
  }
  .nav-count {
    font-size: 11px;
    font-weight: 700;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--surface-2);
    color: var(--text-2);
  }
  .nav-item.active .nav-count {
    background: color-mix(in srgb, var(--accent) 26%, transparent);
    color: var(--accent-2);
  }
  .spacer {
    flex: 1;
  }
  .side-row {
    display: flex;
    align-items: center;
    gap: 11px;
    height: 40px;
    padding: 0 10px;
    border-radius: var(--radius-sm);
    color: var(--text-2);
    font-size: 13.5px;
    font-weight: 500;
    text-decoration: none;
    width: 100%;
    text-align: left;
    transition:
      background-color var(--dur-fast) var(--ease-out),
      color var(--dur-fast) var(--ease-out);
  }
  .side-row:hover {
    background: var(--surface-2);
    color: var(--text);
    text-decoration: none;
  }
  .tasks-btn.busy .nav-icon {
    color: var(--accent-2);
  }
  .tasks-count {
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    display: inline-grid;
    place-items: center;
    border-radius: 999px;
    background: var(--grad-accent);
    color: var(--accent-contrast);
    font-size: 11px;
    font-weight: 700;
    box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 60%, transparent);
    animation: count-pulse 1.8s ease-out infinite;
  }
  @keyframes count-pulse {
    0% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 55%, transparent);
    }
    70% {
      box-shadow: 0 0 0 7px transparent;
    }
    100% {
      box-shadow: 0 0 0 0 transparent;
    }
  }
  .account-chip {
    margin-top: 4px;
    height: auto;
    padding: 9px 8px;
    border-radius: var(--radius-md);
    background: var(--surface-1);
    border: 1px solid var(--border);
  }
  .account-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.25;
  }
  .account-name {
    font-weight: 600;
    font-size: 13px;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .account-kind {
    font-size: 11px;
    color: var(--text-muted);
  }
  .account-kind.offline {
    color: var(--gold);
  }

  @media (max-width: 1080px) {
    .sidebar {
      padding: 16px 10px 12px;
      align-items: center;
    }
    .brand {
      padding: 4px 0 14px;
    }
    .label {
      display: none;
    }
    .new-btn {
      width: 44px;
      padding: 0;
      justify-content: center;
      margin-bottom: 8px;
    }
    .nav {
      align-items: center;
      width: 100%;
    }
    .nav-item,
    .side-row {
      width: 44px;
      height: 42px;
      padding: 0;
      justify-content: center;
      gap: 0;
    }
    .nav-item::before {
      left: -10px;
    }
    .nav-count {
      position: absolute;
      top: 3px;
      right: 2px;
      min-width: 16px;
      padding: 0 4px;
      font-size: 9.5px;
      background: var(--accent);
      color: var(--accent-contrast);
    }
    .tasks-count {
      position: absolute;
      top: 4px;
      right: 2px;
      min-width: 16px;
      height: 16px;
      padding: 0 4px;
      font-size: 9.5px;
    }
    .tasks-btn {
      position: relative;
    }
    .account-chip {
      padding: 5px;
      background: transparent;
      border-color: transparent;
    }
  }
</style>
