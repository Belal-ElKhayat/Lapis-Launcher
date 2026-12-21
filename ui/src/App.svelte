<script lang="ts">
  import { onMount } from 'svelte';
  import { fade, fly } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';
  import { app } from './lib/stores/app.svelte';
  import { router } from './lib/stores/router.svelte';
  import { t } from './lib/i18n';
  import Gem from './lib/components/Gem.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import Toasts from './lib/components/Toasts.svelte';
  import TaskCenter from './lib/components/TaskCenter.svelte';
  import CrashDialog from './lib/components/CrashDialog.svelte';
  import Home from './lib/screens/Home.svelte';
  import Library from './lib/screens/Library.svelte';
  import InstancePage from './lib/screens/InstancePage.svelte';
  import CreateWizard from './lib/screens/CreateWizard.svelte';
  import Discover from './lib/screens/Discover.svelte';
  import Accounts from './lib/screens/Accounts.svelte';
  import Settings from './lib/screens/Settings.svelte';
  import { IS_MOCK } from './lib/api/ipc';

  onMount(() => {
    void app.init();
  });

  const routeKey = $derived(
    router.route.name === 'instance'
      ? `instance:${router.route.id ?? ''}`
      : router.route.name === 'discover'
        ? 'discover'
        : router.route.name
  );
</script>

<div class="app-backdrop" aria-hidden="true"></div>

{#if app.bootError}
  <div class="boot-error">
    <Gem size={64} />
    <h1>{t.common.error}</h1>
    <p class="muted">{app.bootError}</p>
    <button type="button" class="btn btn-primary" onclick={() => location.reload()}>{t.common.retry}</button>
  </div>
{:else if !app.ready}
  <div class="splash" role="status" aria-live="polite">
    <div class="splash-glow" aria-hidden="true"></div>
    <div class="splash-gem">
      <Gem size={148} shimmer float />
    </div>
    <h1 class="splash-title">Lapis Launcher</h1>
    <p class="splash-sub">{t.brand.tagline}</p>
    <div class="splash-bar"><span></span></div>
    <p class="splash-loading muted">{t.common.loading}</p>
    {#if IS_MOCK}
      <p class="splash-demo">Demo data · VITE_MOCK=1</p>
    {/if}
  </div>
{:else}
  <div class="shell">
    <Sidebar />
    <main class="main">
      {#key routeKey}
        <div
          class="page"
          in:fly={{ y: app.dur(10), duration: app.dur(320), easing: cubicOut }}
          out:fade={{ duration: app.dur(110) }}
        >
          {#if router.route.name === 'home'}
            <Home />
          {:else if router.route.name === 'library'}
            <Library />
          {:else if router.route.name === 'instance'}
            <InstancePage id={router.route.id ?? ''} tab={router.route.tab ?? 'overview'} />
          {:else if router.route.name === 'create'}
            <CreateWizard />
          {:else if router.route.name === 'discover'}
            <Discover />
          {:else if router.route.name === 'accounts'}
            <Accounts />
          {:else if router.route.name === 'settings'}
            <Settings section={router.route.section} />
          {/if}
        </div>
      {/key}
    </main>
  </div>
  <Toasts />
  <TaskCenter />
  <CrashDialog />
{/if}

{#if app.ready && app.splashVisible}
  <div class="splash splash-overlay" transition:fade={{ duration: app.dur(420) }} aria-hidden="true">
    <div class="splash-glow"></div>
    <div class="splash-gem">
      <Gem size={148} shimmer float />
    </div>
    <h1 class="splash-title">Lapis Launcher</h1>
    <p class="splash-sub">{t.brand.tagline}</p>
  </div>
{/if}

<style>
  .shell {
    position: relative;
    z-index: 1;
    display: flex;
    height: 100vh;
    width: 100vw;
    overflow: hidden;
  }
  .main {
    flex: 1;
    min-width: 0;
    height: 100%;
    position: relative;
    overflow: hidden;
  }
  .page {
    position: absolute;
    inset: 0;
  }

  .splash {
    position: fixed;
    inset: 0;
    z-index: 100;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    background:
      radial-gradient(700px 460px at 50% 38%, rgba(61, 107, 255, 0.22), transparent 70%),
      var(--bg);
  }
  .splash-glow {
    position: absolute;
    width: 380px;
    height: 380px;
    border-radius: 50%;
    background: radial-gradient(circle, rgba(61, 107, 255, 0.32), transparent 65%);
    filter: blur(10px);
    animation: splash-breathe 3.6s ease-in-out infinite;
    pointer-events: none;
  }
  @keyframes splash-breathe {
    0%,
    100% {
      transform: scale(0.92);
      opacity: 0.7;
    }
    50% {
      transform: scale(1.08);
      opacity: 1;
    }
  }
  .splash-gem {
    position: relative;
    margin-bottom: 8px;
  }
  .splash-title {
    position: relative;
    font-size: 34px;
    font-family: var(--font-display);
    font-weight: 700;
    letter-spacing: -0.03em;
    background: linear-gradient(180deg, #ffffff 20%, #9db8ff 100%);
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
  }
  .splash-sub {
    position: relative;
    color: var(--text-2);
    font-size: 14px;
  }
  .splash-bar {
    position: relative;
    width: 150px;
    height: 3px;
    margin-top: 22px;
    border-radius: 999px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .splash-bar span {
    position: absolute;
    inset: 0;
    border-radius: inherit;
    background: var(--grad-accent);
    transform-origin: left center;
    animation: splash-load 1.5s var(--ease-out) infinite;
  }
  @keyframes splash-load {
    0% {
      transform: translateX(-100%) scaleX(0.5);
    }
    60% {
      transform: translateX(20%) scaleX(0.8);
    }
    100% {
      transform: translateX(110%) scaleX(0.4);
    }
  }
  .splash-loading {
    position: relative;
    font-size: 12px;
    margin-top: 6px;
  }
  .splash-demo {
    position: absolute;
    bottom: 22px;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
  }
  .splash-overlay {
    z-index: 100;
  }

  .boot-error {
    position: relative;
    z-index: 2;
    height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
    padding: 24px;
  }
  .boot-error p {
    max-width: 480px;
    overflow-wrap: anywhere;
  }
</style>
