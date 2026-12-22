<script lang="ts">
  import {
    Sparkles,
    Coffee,
    PackageOpen,
    UserRound,
    ArrowRight,
    Clock3,
    Layers,
    Star,
    Cpu,
    ShieldAlert,
    Plus,
  } from 'lucide-svelte';
  import { app } from '../stores/app.svelte';
  import { router } from '../stores/router.svelte';
  import { t, fmt } from '../i18n';
  import {
    accentFor,
    bannerGradient,
    formatPlaytime,
    heroGlow,
    instanceKindLabel,
    timeAgo,
  } from '../format';
  import PlayButton from '../components/PlayButton.svelte';
  import InstanceCard from '../components/InstanceCard.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Gem from '../components/Gem.svelte';

  const hero = $derived(app.lastPlayed);
  const heroAccent = $derived(hero ? accentFor(hero) : '#3d6bff');
  // Four cards fit the widest single row next to the side column; more would
  // wrap into an orphan row, so the Library link covers everything else.
  const recent = $derived(
    (app.recentInstances.length > 0 ? app.recentInstances : app.installedInstances).slice(0, 4)
  );
  const notesIcons = [Sparkles, Coffee, PackageOpen];
  const greeting = $derived(
    app.activeAccount ? `${t.home.greeting}, ${app.activeAccount.username}` : t.home.greeting
  );
  const heroPhase = $derived(hero ? (app.phases[hero.id] ?? 'idle') : 'idle');
</script>

<div class="screen">
  <div class="screen-inner home">
    <header class="home-head">
      <div>
        <h1>{greeting}</h1>
        <p class="muted home-sub">{t.home.greetingSubtitle}</p>
      </div>
      <a class="btn btn-secondary" href="#/library">
        {t.home.quickSwitchAll} <ArrowRight size={15} />
      </a>
    </header>

    {#if !hero}
      <div class="card first-run">
        <div class="first-run-gem"><Gem size={92} shimmer float /></div>
        <h2>{t.home.hero.noInstances}</h2>
        <p class="muted">{t.home.hero.noInstancesText}</p>
        <button type="button" class="btn btn-primary btn-lg" onclick={() => router.navigate({ name: 'create' })}>
          <Plus size={18} /> {t.home.hero.create}
        </button>
      </div>
    {:else}
      <section
        class="hero"
        style="--hero-accent:{heroAccent}; background: {heroGlow(heroAccent)}, linear-gradient(180deg, rgba(6, 10, 23, 0.12), rgba(6, 10, 23, 0.46)), {bannerGradient(heroAccent)}"
      >
        <div class="hero-grid" aria-hidden="true"></div>
        <div class="hero-content">
          <span class="hero-eyebrow">
            <span class="eyebrow-dot"></span>{t.home.hero.eyebrow}
          </span>
          <h2 class="hero-name">{hero.name}</h2>
          <div class="hero-meta">
            <span class="hero-chip">{instanceKindLabel(hero)}</span>
            <span class="hero-chip">Minecraft {hero.mcVersion}</span>
            {#if hero.group}<span class="hero-chip">{hero.group}</span>{/if}
            <span class="hero-text">
              <Clock3 size={13} /> {hero.lastPlayedAt ? fmt(t.home.hero.lastPlayed, { when: timeAgo(hero.lastPlayedAt) }) : t.home.hero.ready}
            </span>
            <span class="hero-text">·</span>
            <span class="hero-text">{fmt(t.home.hero.playedFor, { time: formatPlaytime(hero.playtimeSecs) })}</span>
          </div>
          <div class="hero-actions">
            <PlayButton instance={hero} size="hero" />
            <div class="hero-status">
              {#if heroPhase === 'running'}
                <span class="status-dot live"></span>{t.home.hero.running}
              {:else if hero.edition === 'horizon'}
                <span class="status-dot"></span>{t.home.hero.ready} · {t.editions.horizon}
              {:else}
                <span class="status-dot"></span>{t.home.hero.ready} · {fmt(t.home.hero.stopsAt, { n: hero.memoryMb })}
              {/if}
            </div>
          </div>
          <p class="hero-hint">
            {hero.edition === 'horizon' ? t.editions.horizonDirect : t.home.hero.firstRun}
          </p>
        </div>
        <div class="hero-art" aria-hidden="true">
          <span class="hero-orbit orbit-1"></span>
          <span class="hero-orbit orbit-2"></span>
          {#if heroPhase === 'running'}<span class="hero-orbit orbit-live"></span>{/if}
          <span class="hero-glyph">{hero.icon ?? '◆'}</span>
        </div>
      </section>

      <div class="home-cols">
        <div class="home-main">
          <section aria-labelledby="jump-title">
            <div class="section-title">
              <h2 id="jump-title">{t.home.quickSwitch}</h2>
              <a class="link-more" href="#/library">{t.home.quickSwitchAll} <ArrowRight size={13} /></a>
            </div>
            <div class="quick-row no-scrollbar">
              {#each recent as inst, i (inst.id)}
                <div class="quick-item stagger-item" style="--i:{i}">
                  <InstanceCard instance={inst} view="compact" />
                </div>
              {/each}
            </div>
          </section>

          <section aria-labelledby="glance-title">
            <div class="section-title">
              <h2 id="glance-title">{t.home.atAGlance}</h2>
            </div>
            <div class="stats-grid">
              <div class="stat card stagger-item" style="--i:0">
                <span class="stat-icon tone-accent"><Layers size={18} /></span>
                <div>
                  <p class="stat-value">{app.instances.length}</p>
                  <p class="stat-label muted">{t.home.statInstances}</p>
                </div>
              </div>
              <div class="stat card stagger-item" style="--i:1">
                <span class="stat-icon tone-gold"><Clock3 size={18} /></span>
                <div>
                  <p class="stat-value">{formatPlaytime(app.totalPlaytime)}</p>
                  <p class="stat-label muted">{t.home.statPlaytime}</p>
                </div>
              </div>
              <div class="stat card stagger-item" style="--i:2">
                <span class="stat-icon tone-success"><Star size={18} /></span>
                <div>
                  <p class="stat-value">{app.favoriteCount}</p>
                  <p class="stat-label muted">{t.home.statFavorites}</p>
                </div>
              </div>
              <div class="stat card stagger-item" style="--i:3">
                <span class="stat-icon tone-violet"><Cpu size={18} /></span>
                <div>
                  <p class="stat-value">{app.java.length}</p>
                  <p class="stat-label muted">{t.home.statJava}</p>
                </div>
              </div>
            </div>
          </section>
        </div>

        <aside class="home-side">
          <section class="card account-card stagger-item" style="--i:1">
            <div class="eyebrow">{t.accounts.title}</div>
            {#if app.activeAccount}
              <div class="account-row">
                <Avatar account={app.activeAccount} size={48} />
                <div class="account-info">
                  <p class="account-name">{app.activeAccount.username}</p>
                  <p class="muted account-meta">
                    {#if app.activeAccount.kind === 'microsoft'}
                      <span class="badge badge-success">{t.accounts.ownsGame}</span>
                    {:else}
                      <span class="badge badge-gold">{t.accounts.offlineBadge}</span>
                    {/if}
                  </p>
                </div>
              </div>
              {#if app.activeAccount.kind === 'offline'}
                <p class="offline-note"><ShieldAlert size={14} /> {t.accounts.warnings.online}</p>
              {/if}
            {:else}
              <div class="account-row">
                <span class="account-empty-icon"><UserRound size={22} /></span>
                <div class="account-info">
                  <p class="account-name">{t.home.noAccount}</p>
                  <p class="muted account-meta">{t.home.noAccountText}</p>
                </div>
              </div>
            {/if}
            <a class="btn btn-secondary account-btn" href="#/accounts">
              {t.home.manageAccounts} <ArrowRight size={14} />
            </a>
          </section>

          <section class="card notes-card stagger-item" style="--i:2">
            <div class="eyebrow">{t.home.news}</div>
            <ul class="notes-list">
              {#each t.home.newsItems as item, i}
                {@const Icon = notesIcons[i % notesIcons.length]}
                <li>
                  <span class="note-icon"><Icon size={15} /></span>
                  <div>
                    <p class="note-title">{item.title}</p>
                    <p class="muted note-text">{item.text}</p>
                  </div>
                </li>
              {/each}
            </ul>
          </section>
        </aside>
      </div>
    {/if}

    <p class="disclaimer">{app.disclaimer}</p>
  </div>
</div>

<style>
  .home-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 22px;
    flex-wrap: wrap;
  }
  .home-sub {
    margin-top: 4px;
    font-size: 14px;
  }

  .first-run {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    gap: 12px;
    padding: 52px 24px;
  }
  .first-run p {
    max-width: 420px;
  }
  .first-run-gem {
    margin-bottom: 6px;
  }

  .hero {
    position: relative;
    display: flex;
    align-items: stretch;
    justify-content: space-between;
    gap: 24px;
    min-height: 252px;
    padding: 30px 34px;
    border-radius: var(--radius-xl);
    overflow: hidden;
    border: 1px solid rgba(255, 255, 255, 0.14);
    box-shadow:
      0 30px 70px -30px color-mix(in srgb, var(--hero-accent) 70%, transparent),
      inset 0 1px 0 rgba(255, 255, 255, 0.16);
  }
  .hero-grid {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(rgba(255, 255, 255, 0.06) 1px, transparent 1px),
      linear-gradient(90deg, rgba(255, 255, 255, 0.06) 1px, transparent 1px);
    background-size: 36px 36px;
    mask-image: radial-gradient(700px 320px at 30% 30%, rgba(0, 0, 0, 0.9), transparent 75%);
    -webkit-mask-image: radial-gradient(700px 320px at 30% 30%, rgba(0, 0, 0, 0.9), transparent 75%);
    pointer-events: none;
  }
  .hero-content {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
    flex: 1;
  }
  .hero-eyebrow {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    color: rgba(255, 255, 255, 0.82);
    padding: 5px 11px 5px 9px;
    border-radius: 999px;
    background: rgba(6, 10, 23, 0.32);
    border: 1px solid rgba(255, 255, 255, 0.16);
    backdrop-filter: blur(8px);
  }
  .eyebrow-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--gold);
    box-shadow: 0 0 12px var(--gold);
  }
  .hero-name {
    margin-top: 14px;
    font-size: clamp(28px, 3.4vw, 40px);
    font-weight: 700;
    letter-spacing: -0.03em;
    color: #fff;
    line-height: 1.08;
    overflow-wrap: anywhere;
    text-shadow: 0 2px 24px rgba(0, 0, 0, 0.35);
  }
  .hero-meta {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px 10px;
    margin-top: 12px;
    color: rgba(255, 255, 255, 0.9);
    font-size: 13px;
  }
  .hero-chip {
    padding: 3px 10px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.16);
    border: 1px solid rgba(255, 255, 255, 0.18);
    font-weight: 600;
    font-size: 12px;
    backdrop-filter: blur(6px);
  }
  .hero-text {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: rgba(255, 255, 255, 0.82);
    font-size: 12.5px;
  }
  .hero-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 14px;
    margin-top: 22px;
  }
  .hero-status {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    color: rgba(255, 255, 255, 0.86);
    font-weight: 500;
  }
  .status-dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.65);
  }
  .status-dot.live {
    background: #6ef0b0;
    box-shadow: 0 0 0 4px rgba(110, 240, 176, 0.22);
  }
  .hero-hint {
    margin-top: 14px;
    font-size: 12px;
    color: rgba(255, 255, 255, 0.62);
    max-width: 440px;
  }
  .hero-art {
    position: relative;
    flex: none;
    width: 220px;
    display: grid;
    place-items: center;
    z-index: 1;
  }
  .hero-orbit {
    position: absolute;
    border-radius: 50%;
    border: 1px solid rgba(255, 255, 255, 0.22);
  }
  .orbit-1 {
    width: 168px;
    height: 168px;
    background: rgba(255, 255, 255, 0.08);
    backdrop-filter: blur(4px);
  }
  .orbit-2 {
    width: 214px;
    height: 214px;
    border-style: dashed;
    border-color: rgba(255, 255, 255, 0.16);
    animation: orbit-spin 26s linear infinite;
  }
  .orbit-live {
    width: 196px;
    height: 196px;
    border: 2px solid rgba(110, 240, 176, 0.65);
    animation: pulse-ring 2.2s var(--ease-out) infinite;
  }
  @keyframes orbit-spin {
    to {
      transform: rotate(360deg);
    }
  }
  .hero-glyph {
    position: relative;
    font-size: 86px;
    line-height: 1;
    filter: drop-shadow(0 14px 22px rgba(0, 0, 0, 0.4));
    transform: rotate(-6deg);
  }

  .home-cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 26px;
    margin-top: 24px;
    align-items: start;
  }
  .home-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 28px;
  }
  .home-side {
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .link-more {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--accent-2);
  }
  .quick-row {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }
  .quick-item {
    display: flex;
    min-width: 0;
  }
  .stats-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }
  .stat {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 14px;
    border-radius: var(--radius-md);
  }
  .stat-icon {
    width: 38px;
    height: 38px;
    flex: none;
    display: grid;
    place-items: center;
    border-radius: 12px;
  }
  .tone-accent {
    background: var(--accent-soft);
    color: var(--accent-2);
  }
  .tone-gold {
    background: var(--gold-soft);
    color: var(--gold);
  }
  .tone-success {
    background: var(--success-soft);
    color: var(--success);
  }
  .tone-violet {
    background: rgba(139, 123, 255, 0.16);
    color: #b3a8ff;
  }
  .stat-value {
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 17px;
    line-height: 1.15;
    white-space: nowrap;
  }
  .stat-label {
    font-size: 11.5px;
    margin-top: 2px;
    white-space: nowrap;
  }

  .account-card,
  .notes-card {
    padding: 16px 18px;
  }
  .account-row {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 12px;
  }
  .account-info {
    min-width: 0;
  }
  .account-name {
    font-weight: 600;
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .account-meta {
    margin-top: 4px;
    font-size: 12px;
    line-height: 1.4;
  }
  .account-empty-icon {
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: 30%;
    display: grid;
    place-items: center;
    background: var(--surface-2);
    color: var(--text-muted);
    border: 1px dashed var(--border-strong);
  }
  .offline-note {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    margin-top: 12px;
    padding: 9px 10px;
    border-radius: var(--radius-sm);
    background: var(--gold-soft);
    color: var(--gold-2);
    font-size: 12px;
    line-height: 1.45;
  }
  .offline-note :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .account-btn {
    width: 100%;
    margin-top: 14px;
    height: 34px;
  }
  .notes-list {
    list-style: none;
    margin: 10px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .notes-list li {
    display: flex;
    gap: 11px;
    align-items: flex-start;
  }
  .note-icon {
    flex: none;
    width: 30px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: var(--surface-2);
    color: var(--accent-2);
  }
  .note-title {
    font-weight: 600;
    font-size: 13px;
  }
  .note-text {
    font-size: 12px;
    line-height: 1.4;
    margin-top: 2px;
  }

  .disclaimer {
    margin-top: 34px;
    padding-top: 16px;
    border-top: 1px solid var(--border);
    text-align: center;
    font-size: 11.5px;
    color: var(--text-muted);
  }

  @media (max-width: 1180px) {
    .home-cols {
      grid-template-columns: 1fr;
    }
    .home-side {
      display: grid;
      grid-template-columns: 1fr 1fr;
      align-items: start;
    }
  }
  @media (max-width: 1000px) {
    .stats-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .hero-art {
      width: 170px;
    }
    .orbit-2 {
      width: 168px;
      height: 168px;
    }
    .orbit-1 {
      width: 132px;
      height: 132px;
    }
    .hero-glyph {
      font-size: 64px;
    }
  }
  @media (max-width: 820px) {
    .home-side {
      grid-template-columns: 1fr;
    }
    .quick-row {
      grid-template-columns: 1fr;
    }
    .hero-art {
      display: none;
    }
  }
</style>
