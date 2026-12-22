import { on } from '../api/ipc';
import { bootstrap, updateSettings as apiUpdateSettings, detectJava, listEditions } from '../api/system';
import * as accountsApi from '../api/accounts';
import * as instancesApi from '../api/instances';
import {
  DEFAULT_SETTINGS,
  type Account,
  type ConsoleEvent,
  type ConsoleStream,
  type EditionInfo,
  type GameExit,
  type Instance,
  type JavaInstall,
  type LaunchOptions,
  type PathsInfo,
  type ProgressUpdate,
  type Settings,
  type TaskInfo,
} from '../api/types';
import { fmt, t } from '../i18n';
import { errorDetails, errorMessage, hexToRgba, isHexColor, mixHex } from '../format';
import { toasts } from './toasts.svelte';
import { router } from './router.svelte';

export type Phase =
  | 'idle'
  | 'preparing'
  | 'downloading'
  | 'installingLoader'
  | 'launching'
  | 'running'
  | 'stopping';

export interface ConsoleLine {
  stream: ConsoleStream;
  line: string;
  ts: number;
}

const LS_ACCOUNT = 'lapis.active-account';
const MAX_CONSOLE_LINES = 2500;
const ACCENT_VARS = [
  '--accent',
  '--accent-2',
  '--accent-strong',
  '--accent-contrast',
  '--accent-soft',
  '--accent-softer',
  '--shadow-glow',
  '--grad-accent',
];

class AppStore {
  ready = $state(false);
  bootError = $state<string | null>(null);
  splashVisible = $state(true);

  displayName = $state('Lapis Launcher');
  version = $state('0.1.0');
  disclaimer = $state(t.footer.disclaimer);
  settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  accounts = $state<Account[]>([]);
  activeAccountId = $state<string | null>(null);
  instances = $state<Instance[]>([]);
  offlineUnlocked = $state(false);
  devOfflineUnlock = $state(false);
  offlineVerifiedAt = $state<string | null>(null);
  msConfigured = $state(false);
  paths = $state<PathsInfo | null>(null);
  java = $state<JavaInstall[]>([]);
  editions = $state<EditionInfo[]>([]);
  offlineWarnings = $state<string[]>([]);
  themes = $state<string[]>(['lapis', 'midnight', 'ember', 'daylight']);
  animationLevels = $state<string[]>(['full', 'reduced', 'off']);
  jvmPresets = $state<string[]>(['balanced', 'low-memory', 'performance']);

  // Runtime state
  tasks = $state<Record<string, TaskInfo>>({});
  progress = $state<Record<string, ProgressUpdate>>({});
  launchTask = $state<Record<string, string>>({});
  phases = $state<Record<string, Phase>>({});
  consoles = $state<Record<string, ConsoleLine[]>>({});
  lastExit = $state<GameExit | null>(null);
  crashDialogOpen = $state(false);
  tasksPanelOpen = $state(false);
  revisions = $state({ accounts: 0, instances: 0, settings: 0, mods: 0, files: 0 });
  prefs = $state({ reduceMotion: false });

  private initialized = false;
  private unlisteners: Array<() => void> = [];

  activeAccount = $derived(this.accounts.find((a) => a.id === this.activeAccountId) ?? null);
  installedInstances = $derived([...this.instances].sort((a, b) => a.sortOrder - b.sortOrder));
  recentInstances = $derived(
    [...this.instances]
      .filter((i) => i.lastPlayedAt)
      .sort((a, b) => (b.lastPlayedAt ?? '').localeCompare(a.lastPlayedAt ?? ''))
  );
  lastPlayed = $derived(this.recentInstances[0] ?? this.installedInstances[0] ?? null);
  totalPlaytime = $derived(this.instances.reduce((sum, i) => sum + i.playtimeSecs, 0));
  favoriteCount = $derived(this.instances.filter((i) => i.favorite).length);
  activeTasks = $derived(
    Object.values(this.tasks)
      .filter((task) => task.status === 'running')
      .sort((a, b) => b.createdAt - a.createdAt)
  );
  recentTasks = $derived(
    Object.values(this.tasks)
      .filter((task) => task.status !== 'running')
      .sort((a, b) => (b.finishedAt ?? 0) - (a.finishedAt ?? 0))
      .slice(0, 6)
  );
  /** Effective motion level: respects the OS reduce-motion preference. */
  motion = $derived(
    this.settings.animations === 'full' && this.prefs.reduceMotion
      ? 'reduced'
      : this.settings.animations
  );
  /** Duration helper scaled by the motion level (ms). */
  dur(ms: number): number {
    return this.motion === 'off' ? 0 : this.motion === 'reduced' ? Math.round(ms * 0.45) : ms;
  }

  async init() {
    if (this.initialized) return;
    this.initialized = true;
    const started = typeof performance !== 'undefined' ? performance.now() : 0;
    try {
      this.bindMotionPreference();
      $effect.root(() => {
        $effect(() => {
          this.applyDom();
        });
      });
      await this.bindEvents();
      const info = await bootstrap();
      this.displayName = info.displayName;
      this.version = info.version;
      this.disclaimer = info.disclaimer;
      this.settings = info.settings;
      this.accounts = info.accounts;
      this.offlineUnlocked = info.offlineUnlocked;
      this.devOfflineUnlock = info.devOfflineUnlock;
      this.offlineVerifiedAt = info.offlineVerifiedAt;
      this.msConfigured = info.msConfigured;
      this.instances = info.instances;
      this.paths = info.paths;
      this.java = info.java;
      this.editions = info.editions;
      this.offlineWarnings = info.offlineWarnings;
      if (info.themes.length) this.themes = info.themes;
      if (info.animationLevels.length) this.animationLevels = info.animationLevels;
      if (info.jvmPresets.length) this.jvmPresets = info.jvmPresets;
      this.activeAccountId = this.pickDefaultAccount();
      this.ready = true;
      const showSplash = info.settings.showSplash;
      const minSplash = showSplash ? (this.motion === 'full' ? 1700 : this.motion === 'reduced' ? 900 : 250) : 0;
      const wait = Math.max(0, minSplash - (performance.now() - started));
      setTimeout(() => {
        this.splashVisible = false;
        if (!info.settings.onboardingDone && info.instances.length === 0) {
          router.navigate({ name: 'library' });
        }
      }, wait);
    } catch (e) {
      this.bootError = errorMessage(e);
      this.splashVisible = false;
    }
  }

  private bindMotionPreference() {
    if (typeof window === 'undefined' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    this.prefs.reduceMotion = mq.matches;
    const onChange = (ev: MediaQueryListEvent) => {
      this.prefs.reduceMotion = ev.matches;
    };
    if (mq.addEventListener) mq.addEventListener('change', onChange);
  }

  private async bindEvents() {
    this.unlisteners.push(
      await on<ProgressUpdate>('lapis://progress', (p) => this.onProgress(p)),
      await on<TaskInfo>('lapis://task', (task) => this.onTask(task)),
      await on<ConsoleEvent>('lapis://console', (ev) => this.onConsole(ev)),
      await on<GameExit>('lapis://game-exit', (exit) => this.onGameExit(exit)),
      await on<{ domain: string }>('lapis://data-changed', (d) => this.onDataChanged(d.domain))
    );
  }

  dispose() {
    for (const fn of this.unlisteners) fn();
    this.unlisteners = [];
  }

  private applyDom() {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;
    root.dataset.theme = this.settings.theme || 'lapis';
    root.dataset.motion = this.motion;
    const accent = this.settings.accent;
    if (accent && isHexColor(accent)) {
      const accent2 = mixHex(accent, '#ffffff', 0.3);
      const strong = mixHex(accent, '#000000', 0.22);
      const contrast = luminance(accent) > 0.62 ? '#0b1020' : '#ffffff';
      root.style.setProperty('--accent', accent);
      root.style.setProperty('--accent-2', accent2);
      root.style.setProperty('--accent-strong', strong);
      root.style.setProperty('--accent-contrast', contrast);
      root.style.setProperty('--accent-soft', hexToRgba(accent, 0.17));
      root.style.setProperty('--accent-softer', hexToRgba(accent, 0.09));
      root.style.setProperty('--shadow-glow', `0 10px 40px -10px ${hexToRgba(accent, 0.55)}`);
      root.style.setProperty(
        '--grad-accent',
        `linear-gradient(135deg, ${accent2} 0%, ${accent} 46%, ${strong} 100%)`
      );
    } else {
      for (const v of ACCENT_VARS) root.style.removeProperty(v);
    }
    document.title = this.displayName;
  }

  private pickDefaultAccount(): string | null {
    let stored: string | null = null;
    try {
      stored = localStorage.getItem(LS_ACCOUNT);
    } catch {
      stored = null;
    }
    if (stored && this.accounts.some((a) => a.id === stored)) return stored;
    const ms = this.accounts.find((a) => a.kind === 'microsoft' && a.ownsGame);
    return ms?.id ?? this.accounts[0]?.id ?? null;
  }

  setActiveAccount(id: string | null) {
    this.activeAccountId = id;
    try {
      if (id) localStorage.setItem(LS_ACCOUNT, id);
      else localStorage.removeItem(LS_ACCOUNT);
    } catch {
      /* storage unavailable */
    }
  }

  // -------------------------------------------------------------------------
  // Event handlers
  // -------------------------------------------------------------------------

  private setPhase(instanceId: string, phase: Phase) {
    this.phases[instanceId] = phase;
  }

  private onProgress(p: ProgressUpdate) {
    this.progress[p.taskId] = p;
    for (const [iid, tid] of Object.entries(this.launchTask)) {
      if (tid !== p.taskId) continue;
      if (p.stage === 'launch') this.setPhase(iid, 'launching');
      else if (p.stage === 'install') this.setPhase(iid, 'installingLoader');
      else if (p.stage === 'prepare') this.setPhase(iid, 'preparing');
      else if (!p.done) this.setPhase(iid, 'downloading');
    }
  }

  private onTask(task: TaskInfo) {
    this.tasks[task.id] = task;
    if (task.kind === 'launch' && task.instanceId) {
      const iid = task.instanceId;
      if (task.status === 'done') {
        if (this.phases[iid] !== 'running') {
          this.setPhase(iid, 'running');
          if (!this.consoles[iid]) this.consoles[iid] = [];
        }
      } else if (task.status === 'failed' || task.status === 'cancelled') {
        this.setPhase(iid, 'idle');
        delete this.launchTask[iid];
        if (task.status === 'failed') {
          toasts.error(t.toasts.launchError, task.error ?? undefined);
        }
      }
    } else if (task.kind === 'install') {
      if (task.status === 'done') toasts.success(t.toasts.installed, task.label);
      else if (task.status === 'failed') toasts.error(t.toasts.installFailed, task.error ?? undefined);
    } else if (task.kind === 'export') {
      if (task.status === 'done') toasts.success(t.toasts.exportDone);
      else if (task.status === 'failed') toasts.error(t.toasts.exportFailed, task.error ?? undefined);
    } else if (task.kind === 'mod' || task.kind === 'modpack' || task.kind === 'import') {
      if (task.status === 'failed') toasts.error(task.label, task.error ?? undefined);
    }
  }

  private onConsole(ev: ConsoleEvent) {
    const list = this.consoles[ev.instanceId] ?? [];
    list.push({ stream: ev.stream, line: ev.line, ts: ev.timestampMs });
    if (list.length > MAX_CONSOLE_LINES) list.splice(0, list.length - MAX_CONSOLE_LINES);
    this.consoles[ev.instanceId] = list;
  }

  private onGameExit(exit: GameExit) {
    this.setPhase(exit.instanceId, 'idle');
    delete this.launchTask[exit.instanceId];
    const instName = this.instances.find((i) => i.id === exit.instanceId)?.name ?? '';
    if (exit.crashed) {
      this.lastExit = exit;
      this.crashDialogOpen = true;
      toasts.error(t.toasts.gameCrashed, exit.analysis?.title ? `${instName}: ${exit.analysis.title}` : instName);
    } else if (exit.exitCode != null && exit.exitCode !== 0) {
      this.lastExit = exit;
      this.crashDialogOpen = true;
      toasts.warning(fmt(t.toasts.gameExitError, { code: exit.exitCode }), instName);
    } else {
      toasts.info(t.toasts.gameExited, instName);
    }
  }

  private onDataChanged(domain: string) {
    if (domain === 'accounts') void this.refreshAccounts();
    else if (domain === 'instances') {
      this.revisions.instances++;
      void this.refreshInstances();
    } else if (domain === 'mods') this.revisions.mods++;
    else if (domain === 'files') this.revisions.files++;
  }

  // -------------------------------------------------------------------------
  // Refresh helpers
  // -------------------------------------------------------------------------

  async refreshAccounts() {
    try {
      const overview = await accountsApi.accountsOverview();
      this.accounts = overview.accounts;
      this.offlineUnlocked = overview.offlineUnlocked;
      this.devOfflineUnlock = overview.devOfflineUnlock;
      this.offlineVerifiedAt = overview.offlineVerifiedAt;
      this.revisions.accounts++;
      if (this.activeAccountId && !this.accounts.some((a) => a.id === this.activeAccountId)) {
        this.activeAccountId = this.pickDefaultAccount();
      }
      if (!this.activeAccountId) this.activeAccountId = this.pickDefaultAccount();
    } catch {
      /* keep the previous list */
    }
  }

  async refreshInstances() {
    try {
      this.instances = await instancesApi.listInstances();
    } catch {
      /* keep the previous list */
    }
  }

  async refreshJava() {
    try {
      this.java = await detectJava();
    } catch {
      /* ignore */
    }
  }

  async refreshEditions() {
    this.editions = await listEditions();
  }

  // -------------------------------------------------------------------------
  // Actions
  // -------------------------------------------------------------------------

  async saveSettings(patch: Partial<Settings>) {
    const previous = { ...this.settings };
    this.settings = { ...this.settings, ...patch };
    try {
      this.settings = await apiUpdateSettings(this.settings);
    } catch (e) {
      this.settings = previous;
      toasts.error(t.toasts.settingsError, errorMessage(e), errorDetails(e));
    }
  }

  async saveInstance(instance: Instance): Promise<Instance | null> {
    try {
      const saved = await instancesApi.updateInstance(instance);
      const idx = this.instances.findIndex((i) => i.id === saved.id);
      if (idx >= 0) this.instances[idx] = saved;
      return saved;
    } catch (e) {
      toasts.error(t.toasts.saveError, errorMessage(e), errorDetails(e));
      return null;
    }
  }

  async launch(instanceId: string, options?: LaunchOptions) {
    const inst = this.instances.find((i) => i.id === instanceId);
    if (!inst) return;
    const phase = this.phases[instanceId] ?? 'idle';
    if (phase !== 'idle') return;
    const account = this.activeAccount;
    // Bedrock signs in with its own Xbox account inside the game.
    if (!account && inst.edition !== 'bedrock') {
      toasts.error(t.play.noAccount, t.home.noAccountText);
      router.navigate({ name: 'accounts' });
      return;
    }
    this.setPhase(instanceId, 'preparing');
    const lines = this.consoles[instanceId] ?? (this.consoles[instanceId] = []);
    lines.push({
      stream: 'system',
      line: `── Launching ${inst.name}${options?.quickPlay ? ` · quick play ${options.quickPlay}` : ''} ──`,
      ts: Date.now(),
    });
    try {
      const taskId = await instancesApi.launchInstance(instanceId, account?.id ?? '', options);
      this.launchTask[instanceId] = taskId;
      if (!this.tasks[taskId]) {
        this.tasks[taskId] = {
          id: taskId,
          kind: 'launch',
          label: `Launching ${inst.name}`,
          instanceId,
          status: 'running',
          error: null,
          pid: null,
          createdAt: Math.floor(Date.now() / 1000),
          finishedAt: null,
        };
      }
    } catch (e) {
      this.setPhase(instanceId, 'idle');
      delete this.launchTask[instanceId];
      toasts.error(t.toasts.launchError, errorMessage(e), errorDetails(e));
    }
  }

  async stop(instanceId: string) {
    const phase = this.phases[instanceId] ?? 'idle';
    if (phase !== 'running' && phase !== 'launching' && phase !== 'preparing' && phase !== 'downloading') return;
    if (phase === 'running' && this.instances.find((i) => i.id === instanceId)?.edition === 'bedrock') {
      toasts.info(t.play.bedrockCloseHint);
      return;
    }
    const launchTaskId = this.launchTask[instanceId];
    this.setPhase(instanceId, 'stopping');
    try {
      if (phase === 'running' || !launchTaskId) await instancesApi.killGame(instanceId);
      else await instancesApi.cancelTask(launchTaskId);
    } catch (e) {
      toasts.error(t.toasts.launchError, errorMessage(e));
      this.setPhase(instanceId, 'running');
      return;
    }
    // Safety net: never leave the button stuck in "stopping".
    setTimeout(() => {
      if (this.phases[instanceId] === 'stopping') {
        this.setPhase(instanceId, 'idle');
        delete this.launchTask[instanceId];
      }
    }, 6000);
  }

  async install(instanceId: string): Promise<boolean> {
    try {
      const taskId = await instancesApi.installInstance(instanceId);
      if (!this.tasks[taskId]) {
        const inst = this.instances.find((i) => i.id === instanceId);
        this.tasks[taskId] = {
          id: taskId,
          kind: 'install',
          label: `Installing ${inst?.name ?? 'instance'}`,
          instanceId,
          status: 'running',
          error: null,
          pid: null,
          createdAt: Math.floor(Date.now() / 1000),
          finishedAt: null,
        };
      }
      return true;
    } catch (e) {
      toasts.error(t.toasts.installFailed, errorMessage(e), errorDetails(e));
      return false;
    }
  }

  async cancelTask(taskId: string) {
    try {
      await instancesApi.cancelTask(taskId);
    } catch (e) {
      toasts.error(t.tasks.failed, errorMessage(e));
    }
  }

  clearConsole(instanceId: string) {
    this.consoles[instanceId] = [];
  }

  consoleFor(instanceId: string): ConsoleLine[] {
    return this.consoles[instanceId] ?? [];
  }

  /** The active install/mod task for an instance, if any. */
  taskForInstance(instanceId: string, kinds: string[] = ['install']): TaskInfo | null {
    const list = Object.values(this.tasks).filter(
      (task) => task.instanceId === instanceId && kinds.includes(task.kind) && task.status === 'running'
    );
    return list[0] ?? null;
  }

  progressFor(taskId: string | null | undefined): ProgressUpdate | null {
    if (!taskId) return null;
    return this.progress[taskId] ?? null;
  }
}

function luminance(hex: string): number {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return 0;
  const n = parseInt(m[1], 16);
  const r = ((n >> 16) & 255) / 255;
  const g = ((n >> 8) & 255) / 255;
  const b = (n & 255) / 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export const app = new AppStore();
