/**
 * In-browser mock backend for `VITE_MOCK=1`.
 *
 * Implements every Tauri command the UI calls, plus the event stream
 * (progress, console, task, game-exit, data-changed) so the whole interface
 * can be developed, tested and screenshotted without the Rust side.
 */
import { ApiError } from '../api/ipc';
import { en } from '../i18n/en';
import type {
  Account,
  BootstrapInfo,
  ConsoleEvent,
  DirEntryInfo,
  EditionInfo,
  GameExit,
  Instance,
  InstalledMod,
  JavaInstall,
  LoaderKind,
  LoaderVersionInfo,
  LogEntry,
  ModInstallResult,
  ModUpdate,
  ProgressUpdate,
  Settings,
  TaskInfo,
  VersionSummary,
} from '../api/types';

type Listener = (payload: unknown) => void;
const listeners = new Map<string, Set<Listener>>();

function emit(event: string, payload: unknown) {
  const set = listeners.get(event);
  if (!set) return;
  for (const cb of set) {
    try {
      cb(payload);
    } catch (e) {
      console.error('mock listener failed', e);
    }
  }
}

export function mockListen(event: string, cb: Listener): () => void {
  let set = listeners.get(event);
  if (!set) {
    set = new Set();
    listeners.set(event, set);
  }
  set.add(cb);
  return () => set!.delete(cb);
}

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

const NOW = Date.now();
const iso = (daysAgo: number, hoursAgo = 0, minutesAgo = 0) =>
  new Date(NOW - daysAgo * 86400000 - hoursAgo * 3600000 - minutesAgo * 60000).toISOString();

function uid(prefix: string): string {
  return `${prefix}-${Math.random().toString(36).slice(2, 8)}${Date.now().toString(36).slice(-4)}`;
}

function clone<T>(v: T): T {
  return JSON.parse(JSON.stringify(v)) as T;
}

function arg<T>(args: Record<string, unknown> | undefined, key: string): T {
  return (args?.[key] ?? undefined) as T;
}

const timers: number[] = [];
function later(fn: () => void, ms: number) {
  const id = window.setTimeout(fn, ms);
  timers.push(id);
  return id;
}

// ---------------------------------------------------------------------------
// fake data
// ---------------------------------------------------------------------------

const MS_UUID = 'a3f0c2d4-8e1b-4b7a-9c2d-1f5e6a7b8c9d';
const OFFLINE_UUID = '5627dd98-e6be-3c21-b8a8-e92344183641';
const OFFLINE_UUID_ALEX = '36532b5e-c442-3dbb-a24c-c7e55d0f979a';

const accounts: Account[] = [
  {
    id: MS_UUID,
    kind: 'microsoft',
    username: 'LapisPlayer',
    uuid: MS_UUID,
    skinUrl: null,
    skinPath: null,
    ownsGame: true,
    verifiedAt: iso(0, 3),
    createdAt: iso(42),
  },
  {
    id: OFFLINE_UUID,
    kind: 'offline',
    username: 'Steve',
    uuid: OFFLINE_UUID,
    skinUrl: null,
    skinPath: null,
    ownsGame: false,
    verifiedAt: null,
    createdAt: iso(20),
  },
];

let settings: Settings = {
  theme: 'lapis',
  accent: null,
  animations: 'full',
  defaultMemoryMb: 4096,
  jvmPreset: 'balanced',
  downloadConcurrency: 12,
  defaultJavaPath: null,
  showSnapshots: false,
  experimentalEditions: false,
  hideOnLaunch: false,
  confirmDelete: true,
  showSplash: true,
  onboardingDone: true,
};

const javaInstalls: JavaInstall[] = [
  {
    path: 'C:\\Program Files\\Eclipse Adoptium\\jdk-21.0.5.11-hotspot\\bin\\java.exe',
    major: 21,
    version: '21.0.5',
    arch: 'x64',
    vendor: 'Eclipse Adoptium',
    source: 'common-dirs',
    managed: false,
  },
  {
    path: 'C:\\Program Files\\Microsoft\\jdk-17.0.12.7-hotspot\\bin\\java.exe',
    major: 17,
    version: '17.0.12',
    arch: 'x64',
    vendor: 'Microsoft',
    source: 'registry',
    managed: false,
  },
  {
    path: 'C:\\Users\\Player\\AppData\\Roaming\\dev.lapislauncher.app\\runtimes\\java-runtime-epsilon\\bin\\java.exe',
    major: 25,
    version: '25.0.1',
    arch: 'x64',
    vendor: 'Eclipse Adoptium',
    source: 'managed',
    managed: true,
  },
];

function mkInstance(p: Partial<Instance> & { id: string; name: string }): Instance {
  return {
    icon: null,
    accent: null,
    edition: 'java',
    mcVersion: '1.21.1',
    loader: 'vanilla',
    loaderVersion: null,
    javaPath: null,
    javaMajor: null,
    memoryMb: 4096,
    minMemoryMb: null,
    jvmPreset: 'balanced',
    jvmArgs: [],
    resolution: null,
    fullscreen: false,
    createdAt: iso(30),
    lastPlayedAt: null,
    playtimeSecs: 0,
    notes: '',
    tags: [],
    favorite: false,
    group: null,
    sortOrder: 0,
    resolvedVersionId: null,
    ...p,
  };
}

const instances: Instance[] = [
  mkInstance({
    id: 'inst-fabulous',
    name: 'Fabulous World',
    icon: '🌿',
    accent: '#3d6bff',
    mcVersion: '1.21.1',
    loader: 'fabric',
    loaderVersion: '0.16.9',
    memoryMb: 4096,
    group: 'Survival',
    tags: ['survival', 'friends'],
    favorite: true,
    createdAt: iso(34),
    lastPlayedAt: iso(0, 2, 14),
    playtimeSecs: 18 * 3600 + 1840,
    sortOrder: 0,
    resolvedVersionId: 'fabric-loader-0.16.9-1.21.1',
    notes:
      'Long-term survival world with friends.\nServer: play.fabulous.example\nMods are kept light for performance.',
  }),
  mkInstance({
    id: 'inst-neoforge',
    name: 'NeoForge Lab',
    icon: '⚗️',
    accent: '#ff7a45',
    mcVersion: '1.21.1',
    loader: 'neoforge',
    loaderVersion: '21.1.72',
    memoryMb: 6144,
    group: 'Modded',
    tags: ['tech'],
    favorite: true,
    createdAt: iso(22),
    lastPlayedAt: iso(1, 4),
    playtimeSecs: 7 * 3600 + 620,
    sortOrder: 1,
    resolvedVersionId: 'neoforge-21.1.72',
    notes: 'Testing Create contraptions on NeoForge 1.21.1.',
  }),
  mkInstance({
    id: 'inst-gearworks',
    name: 'Gearworks Factory',
    icon: '⚙️',
    accent: '#f4c35a',
    mcVersion: '1.20.1',
    loader: 'forge',
    loaderVersion: '47.3.0',
    memoryMb: 6144,
    jvmPreset: 'performance',
    group: 'Modded',
    tags: ['create', 'automation'],
    createdAt: iso(61),
    lastPlayedAt: iso(4, 1),
    playtimeSecs: 32 * 3600 + 2110,
    sortOrder: 2,
    resolvedVersionId: '1.20.1-forge-47.3.0',
  }),
  mkInstance({
    id: 'inst-quilt',
    name: 'Quilt Experiments',
    icon: '🧪',
    accent: '#8b7bff',
    mcVersion: '1.21.1',
    loader: 'quilt',
    loaderVersion: '0.27.1',
    memoryMb: 3072,
    group: 'Modded',
    tags: ['testing'],
    createdAt: iso(12),
    lastPlayedAt: iso(9, 6),
    playtimeSecs: 2 * 3600 + 140,
    sortOrder: 3,
    resolvedVersionId: 'quilt-loader-0.27.1-1.21.1',
  }),
  mkInstance({
    id: 'inst-speedrun',
    name: 'Speedrun 1.16.1',
    icon: '⚡',
    accent: '#3ecf8e',
    mcVersion: '1.16.1',
    memoryMb: 2048,
    jvmPreset: 'low-memory',
    resolution: { width: 1280, height: 720 },
    group: 'Vanilla',
    tags: ['speedrun'],
    createdAt: iso(48),
    lastPlayedAt: iso(6, 2),
    playtimeSecs: 5 * 3600 + 300,
    sortOrder: 4,
  }),
  mkInstance({
    id: 'inst-nostalgia',
    name: 'Nostalgia 1.8.9',
    icon: '📼',
    accent: '#7b9bff',
    mcVersion: '1.8.9',
    memoryMb: 2048,
    group: 'Vanilla',
    tags: ['pvp', 'old'],
    createdAt: iso(75),
    lastPlayedAt: iso(14, 3),
    playtimeSecs: 1 * 3600 + 2200,
    sortOrder: 5,
  }),
  mkInstance({
    id: 'inst-vanilla',
    name: 'Vanilla 1.21.4',
    icon: '🧊',
    accent: '#2a54e8',
    mcVersion: '1.21.4',
    memoryMb: 4096,
    createdAt: iso(2),
    sortOrder: 6,
  }),
  mkInstance({
    id: 'inst-horizon',
    name: 'Horizon 26.3',
    icon: '⚡',
    accent: '#f4c35a',
    edition: 'horizon',
    mcVersion: '26.3',
    loader: 'vanilla',
    group: 'Rust',
    tags: ['experimental', 'rust'],
    createdAt: iso(1),
    lastPlayedAt: iso(2, 5),
    playtimeSecs: 2 * 3600 + 140,
    sortOrder: 7,
    notes:
      'Minecraft Java Edition rewritten in Rust. Lapis starts horizon-client directly without opening the Horizon launcher.',
  }),
  mkInstance({
    id: 'inst-bedrock',
    name: 'Bedrock 1.21.50',
    icon: '🧱',
    accent: '#e8663c',
    edition: 'bedrock',
    mcVersion: '1.21.50.7',
    loader: 'vanilla',
    group: 'Store',
    tags: ['windows', 'store'],
    createdAt: iso(6),
    lastPlayedAt: iso(3, 2),
    playtimeSecs: 3 * 3600 + 1200,
    sortOrder: 8,
    notes:
      'Microsoft Store copy. Worlds and Xbox sign-in are shared with the installed game; Lapis only starts it.',
  }),
];

const mods: Record<string, InstalledMod[]> = {
  'inst-fabulous': [
    mkMod('fabric-api-0.110.5+1.21.1.jar', 'fabric-api', 'P7dR8mSH', 'Fabric API', '0.110.5+1.21.1'),
    mkMod('sodium-fabric-0.6.5+mc1.21.1.jar', 'sodium', 'AANobbMI', 'Sodium', '0.6.5+mc1.21.1'),
    mkMod('lithium-fabric-0.14.2+mc1.21.1.jar', 'lithium', 'gvQqBUqZ', 'Lithium', '0.14.2+mc1.21.1'),
    mkMod('iris-fabric-1.8.1+mc1.21.1.jar', 'iris', 'YL57xq9U', 'Iris Shaders', '1.8.1+mc1.21.1'),
    mkMod('modmenu-11.0.3.jar', 'modmenu', 'mOgUt4GM', 'Mod Menu', '11.0.3'),
    mkMod('ferritecore-7.0.1-fabric.jar', 'ferritecore', 'uXXizFIs', 'FerriteCore', '7.0.1'),
    mkMod('immediatelyfast-1.3.2+1.21.1.jar', 'immediatelyfast', '5ZwdcRci', 'ImmediatelyFast', '1.3.2+1.21.1', false),
  ],
  'inst-neoforge': [
    mkMod('jei-1.21.1-neoforge-19.18.0.258.jar', 'jei', 'nREJLRnV', 'Just Enough Items', '19.18.0.258'),
    mkMod('jade-1.21.1-neoforge-15.8.2.jar', 'jade', 'nvBVmWNw', 'Jade', '15.8.2'),
    mkMod('ferritecore-7.0.1-neoforge.jar', 'ferritecore', 'uXXizFIs', 'FerriteCore', '7.0.1'),
    mkMod('appleskin-neoforge-mc1.21-3.0.5.jar', 'appleskin', 'EsAfCjFV', 'AppleSkin', '3.0.5'),
  ],
  'inst-gearworks': [
    mkMod('create-1.20.1-0.5.1.j.jar', 'create', 'LNytGWDc', 'Create', '0.5.1.j'),
    mkMod('jei-1.20.1-forge-15.19.0.105.jar', 'jei', 'nREJLRnV', 'Just Enough Items', '15.19.0.105'),
    mkMod('jade-1.20.1-forge-11.11.0.jar', 'jade', 'nvBVmWNw', 'Jade', '11.11.0'),
    mkMod('chunky-1.3.146-forge.jar', 'chunky', 'fALzjamp', 'Chunky', '1.3.146'),
  ],
};

function mkMod(
  filename: string,
  projectId: string,
  _catalogId: string,
  name: string,
  versionNumber: string,
  enabled = true
): InstalledMod {
  return {
    filename: enabled ? filename : `${filename}.disabled`,
    projectId: projectId === '' ? null : projectId,
    versionId: uid('ver'),
    name,
    versionNumber,
    sha1: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4',
    enabled,
    source: 'modrinth',
    installedAt: iso(5),
  };
}

// Resource packs / worlds / screenshots per instance
interface ExtraFiles {
  resourcepacks: DirEntryInfo[];
  saves: DirEntryInfo[];
  screenshots: DirEntryInfo[];
  shaderpacks: DirEntryInfo[];
}

function pack(name: string, size: number, days: number): DirEntryInfo {
  return { name, path: `/mock/${name}`, isDir: false, size, modifiedMs: NOW - days * 86400000 };
}

const extras: Record<string, ExtraFiles> = {
  'inst-fabulous': {
    resourcepacks: [
      pack('FreshAnimations_v1.9.3.zip', 33554432, 12),
      pack('StayTrue-1.21.zip', 8388608, 25),
      pack('Low_On_Fire_1.21.zip', 102400, 40),
    ],
    saves: [
      { name: 'Fabulous World', path: '/mock/saves/Fabulous World', isDir: true, size: 0, modifiedMs: NOW - 2 * 86400000 },
      { name: 'Creative Flat', path: '/mock/saves/Creative Flat', isDir: true, size: 0, modifiedMs: NOW - 20 * 86400000 },
      { name: 'Skyblock', path: '/mock/saves/Skyblock', isDir: true, size: 0, modifiedMs: NOW - 33 * 86400000 },
    ],
    screenshots: [
      pack('2026-12-19_21.14.08.png', 2411724, 1),
      pack('2026-12-18_17.02.55.png', 3145728, 2),
      pack('2026-12-14_11.48.30.png', 2097152, 6),
    ],
    shaderpacks: [pack('ComplementaryReimagined_r5.3.zip', 18874368, 10)],
  },
};

const LOG_SAMPLE = [
  '[12:04:11] [main/INFO]: ModLauncher running: args [--username, LapisPlayer, --version, fabric-loader-0.16.9-1.21.1]',
  '[12:04:11] [main/INFO]: Loading 62 mods:',
  '\t- fabric-api 0.110.5+1.21.1',
  '\t- fabricloader 0.16.9',
  '\t- ferritecore 7.0.1',
  '\t- iris 1.8.1+mc1.21.1',
  '\t- lithium 0.14.2+mc1.21.1',
  '\t- minecraft 1.21.1',
  '\t- modmenu 11.0.3',
  '\t- sodium 0.6.5+mc1.21.1',
  '[12:04:12] [main/INFO]: SpongePowered MIXIN Subsystem started',
  '[12:04:13] [main/INFO]: Java is OpenJDK Runtime Environment, version 21.0.5, vendor Eclipse Adoptium',
  '[12:04:14] [Render thread/INFO]: Setting user: LapisPlayer',
  '[12:04:14] [Render thread/INFO]: Backend API: NVIDIA GeForce RTX 3060/PCIe/SSE2 GL version 3.2.0 NVIDIA 560.94',
  '[12:04:15] [Render thread/INFO]: Using 4 threads for chunk building',
  '[12:04:16] [Render thread/INFO]: Started 10 worker threads',
  '[12:04:18] [Render thread/WARN]: Unable to resolve texture for block model minecraft:cherry_sign — using fallback',
  '[12:04:19] [Render thread/INFO]: Loaded 1451 recipes',
  '[12:04:20] [Render thread/INFO]: Loaded 1200 advancements',
  '[12:04:21] [Render thread/INFO]: Sound engine started',
  '[12:04:22] [Render thread/INFO]: Created: 1024x512x4 minecraft:textures/atlas/blocks.png-atlas',
  '[12:04:23] [Render thread/INFO]: Joined world "Fabulous World" [dimension minecraft:overworld]',
  '[12:04:24] [Render thread/INFO]: Preparing spawn area: 96%',
  '[12:04:28] [Render thread/INFO]: Time elapsed: 4213 ms',
  '[12:04:29] [Render thread/ERROR]: Failed to read shader option from pack ',
  '[12:04:29] [Render thread/ERROR]:   at net.irisshaders.iris.pipeline.ShaderPackOptions.load(ShaderPackOptions.java:112)',
  '[12:04:31] [Render thread/INFO]: Loaded shader pack: ComplementaryReimagined_r5.3.zip',
  '[12:05:02] [Server thread/INFO]: Steve joined the game',
  '[12:05:04] [Render thread/INFO]: [System] [CHAT] <Steve> this world looks amazing with the new shaders',
  '[12:06:18] [Render thread/INFO]: Saved screenshot as screenshots/2026-12-19_21.14.08.png',
  '[12:07:41] [Render thread/INFO]: Stopping singleplayer server',
  '[12:07:42] [Render thread/INFO]: Saving players',
  '[12:07:42] [Render thread/INFO]: Saving worlds',
  '[12:07:43] [Render thread/INFO]: Saving chunks for level "Fabulous World"',
  '[12:07:44] [Render thread/INFO]: ThreadedAnvilChunkStorage: All dimensions are saved',
  '[12:07:45] [Render thread/INFO]: Stopping!',
];

const HORIZON_LOG = [
  '[12:04:11] [INFO] horizon-client v0.2.97 (Minecraft 26.3)',
  '[12:04:11] [INFO] Starting horizon-client directly from Lapis',
  '[12:04:11] [INFO] Resources: C:\\Users\\Player\\AppData\\Roaming\\horizon-launcher\\versions\\v0.2.97\\.local\\horizon-client\\26.3',
  '[12:04:11] [INFO] Game dir: C:\\Users\\Player\\AppData\\Roaming\\horizon',
  '[12:04:12] [INFO] Authenticated player: LapisPlayer',
  '[12:04:12] [INFO] Using OpenGL 3.3 backend',
  '[12:04:13] [INFO] Loading terrain atlas (512 tiles)',
  '[12:04:14] [INFO] Loaded 1451 recipes',
  '[12:04:15] [INFO] Preparing spawn area: 96%',
  '[12:04:16] [INFO] Joined world "New World"',
  '[12:05:02] [INFO] Steve joined the game',
  '[12:05:04] [INFO] [CHAT] <Steve> this runs in Rust!',
  '[12:07:45] [INFO] Stopping!',
];

const BEDROCK_LOG = [
  '[12:04:11] [INFO] Minecraft: Bedrock Edition (Microsoft Store package)',
  '[12:04:11] [INFO] Activated by Lapis Launcher; no arguments or session files are passed',
  '[12:04:12] [INFO] Xbox sign-in handled by Minecraft: LapisPlayer',
  '[12:04:12] [INFO] Data folder: %LOCALAPPDATA%\\Packages\\Microsoft.MinecraftUWP_8wekyb3d8bbwe\\LocalState',
  '[12:04:13] [INFO] Renderer: RenderDragon',
  '[12:04:15] [INFO] Loading world "Bedrock World"',
  '[12:05:02] [INFO] Steve joined the game',
  '[12:07:45] [INFO] Closing Minecraft',
];

function savedLogs(instanceId: string): LogEntry[] {
  const base: LogEntry[] = [
    { name: 'logs/latest.log', kind: 'log', size: 48213, modifiedMs: NOW - 2 * 3600000 },
    { name: 'logs/debug.log', kind: 'log', size: 139211, modifiedMs: NOW - 2 * 3600000 },
    { name: 'logs/2026-12-18-4.log', kind: 'log', size: 44120, modifiedMs: NOW - 26 * 3600000 },
    { name: 'logs/2026-12-14-2.log', kind: 'log', size: 39870, modifiedMs: NOW - 5 * 86400000 },
  ];
  if (instanceId === 'inst-nostalgia') {
    return [
      {
        name: 'crash-reports/crash-2026-12-07_18.42.11-client.txt',
        kind: 'crash',
        size: 8420,
        modifiedMs: NOW - 14 * 86400000,
      },
      ...base.slice(0, 2),
    ];
  }
  return base;
}

// ---------------------------------------------------------------------------
// Modrinth catalog
// ---------------------------------------------------------------------------

interface CatalogItem {
  id: string;
  slug: string;
  type: 'mod' | 'modpack' | 'resourcepack' | 'shader';
  title: string;
  author: string;
  description: string;
  categories: string[];
  loaders: string[];
  gameVersions: string[];
  downloads: number;
  follows: number;
  color: number;
  latest: string;
  body?: string;
  links?: { source?: string; issues?: string; wiki?: string; discord?: string };
}

const ALL_LOADERS = ['fabric', 'quilt', 'neoforge', 'forge'];
const GAME_VERSIONS = ['1.21.4', '1.21.1', '1.20.1'];

function mod(
  id: string,
  slug: string,
  title: string,
  author: string,
  description: string,
  categories: string[],
  loaders: string[],
  downloads: number,
  follows: number,
  color: number,
  latest: string,
  gameVersions: string[] = GAME_VERSIONS
): CatalogItem {
  return { id, slug, type: 'mod', title, author, description, categories, loaders, gameVersions, downloads, follows, color, latest };
}

const catalog: CatalogItem[] = [
  mod('AANobbMI', 'sodium', 'Sodium', 'jellysquid3', 'Fast rendering engine that greatly improves frame rates and fixes many graphical issues.', ['optimization'], ALL_LOADERS, 98400000, 21300, 0x4fa8e8, '0.6.5+mc1.21.1', ['1.21.4', '1.21.1', '1.21', '1.20.1']),
  mod('P7dR8mSH', 'fabric-api', 'Fabric API', 'FabricMC', 'Lightweight and modular API providing common hooks and interoperability for mods.', ['library'], ['fabric', 'quilt'], 112300000, 9420, 0xdbb47c, '0.110.5+1.21.1'),
  mod('9s6osm5g', 'cloth-config', 'Cloth Config API', 'shedaniel', 'Configuration screen builder with JSON and TOML backends for mod developers.', ['library', 'management'], ALL_LOADERS, 64000000, 3110, 0xd9774f, '15.0.140'),
  mod('mOgUt4GM', 'mod-menu', 'Mod Menu', 'Prospector', 'Adds a screen to view, configure and manage your installed mods.', ['management', 'utility'], ['fabric', 'quilt', 'neoforge'], 84600000, 5200, 0x5c9bd6, '11.0.3'),
  mod('gvQqBUqZ', 'lithium', 'Lithium', 'jellysquid3', 'No-compromises game logic and server optimization mod. Improves tick times without changing behaviour.', ['optimization'], ALL_LOADERS, 71200000, 12800, 0x68a7e8, '0.14.2+mc1.21.1'),
  mod('YL57xq9U', 'iris', 'Iris Shaders', 'coderbot', 'A modern shaders mod for Minecraft intended to be compatible with existing shader packs.', ['optimization', 'decoration'], ['fabric', 'quilt', 'neoforge'], 52800000, 11500, 0x7d6ce8, '1.8.1+mc1.21.1'),
  mod('uXXizFIs', 'ferritecore', 'FerriteCore', 'malte0811', 'Memory usage optimizations for Minecraft, reducing heap usage by up to 30%.', ['optimization'], ALL_LOADERS, 39100000, 4300, 0x8b5a3c, '7.0.1'),
  mod('5ZwdcRci', 'immediatelyfast', 'ImmediatelyFast', 'RaphiMC', 'Optimizes immediate-mode rendering of the client, making GUIs and HUDs much faster.', ['optimization'], ['fabric', 'quilt', 'neoforge'], 28400000, 3100, 0xf0a43c, '1.3.2+1.21.1'),
  mod('nREJLRnV', 'jei', 'Just Enough Items', 'mezz', 'View items and recipes, a staple of modded Minecraft since 2011.', ['utility', 'management'], ALL_LOADERS, 87500000, 8400, 0x4b8bd6, '19.18.0.258', ['1.21.4', '1.21.1', '1.20.1']),
  mod('LNytGWDc', 'create', 'Create', 'simibubi', 'Aesthetic technology: rotating gears, kinetic contraptions and automation with style.', ['technology', 'decoration'], ALL_LOADERS, 46900000, 15600, 0xd4a24c, '0.5.1.j', ['1.21.4', '1.21.1', '1.20.1']),
  mod('uCdwusMi', 'distant-horizons', 'Distant Horizons', 'James Seibel', 'LOD rendering that lets you see huge distances without melting your GPU.', ['optimization', 'worldgen'], ALL_LOADERS, 18700000, 4700, 0x4f9e8f, '2.2.1-b'),
  mod('nvBVmWNw', 'jade', 'Jade', 'Snownee', 'Shows information about the block, fluid or entity you are looking at.', ['utility', 'information'], ALL_LOADERS, 44300000, 3900, 0x5fbf7a, '15.8.2'),
  mod('EsAfCjFV', 'appleskin', 'AppleSkin', 'squeek502', 'Food-related HUD improvements: saturation, exhaustion and hunger previews.', ['food', 'utility'], ALL_LOADERS, 30200000, 2600, 0xd9534f, '3.0.5'),
  mod('R2Xdbngy', 'farmers-delight', "Farmer's Delight", 'vectorwing', 'Expands farming and cooking with new crops, tools and cozy meals.', ['food', 'equipment'], ['fabric', 'quilt', 'neoforge', 'forge'], 25800000, 5900, 0x6fae3c, '1.2.6'),
  mod('9eGKb6K1', 'simple-voice-chat', 'Simple Voice Chat', 'henkelmax', 'Proximity voice chat for Minecraft with a clean, open-source voice server.', ['utility', 'social'], ALL_LOADERS, 22400000, 2800, 0x3fb6a8, '2.5.26'),
  mod('fALzjamp', 'chunky', 'Chunky', 'pop4959', 'Pre-generates chunks so your world loads faster when you explore.', ['utility', 'optimization'], ALL_LOADERS, 16100000, 1700, 0x9a7b4f, '1.4.16'),
  mod('1bokaNcj', 'xaeros-minimap', "Xaero's Minimap", 'Xaero96', 'A clean, highly configurable minimap with waypoints and entity radar.', ['utility', 'map'], ALL_LOADERS, 58900000, 6100, 0x3d7fd4, '24.6.1'),
];

catalog.push(
  {
    id: 'R6Glnqli',
    slug: 'complementary-reimagined',
    type: 'shader',
    title: 'Complementary Shaders — Reimagined',
    author: 'EminGT',
    description: 'A well-balanced shader pack with beautiful lighting, clouds and water, tuned for playability.',
    categories: ['shaders', 'realistic'],
    loaders: ['iris', 'optifine'],
    gameVersions: GAME_VERSIONS,
    downloads: 35600000,
    follows: 7300,
    color: 0x4aa3df,
    latest: 'r5.3',
  },
  {
    id: 'bliss0001',
    slug: 'bliss-shaders',
    type: 'shader',
    title: 'Bliss Shaders',
    author: 'Xonk',
    description: 'Soft, cinematic lighting with performance in mind. Great on mid-range graphics cards.',
    categories: ['shaders', 'realistic'],
    loaders: ['iris', 'optifine'],
    gameVersions: GAME_VERSIONS,
    downloads: 12400000,
    follows: 2900,
    color: 0xe0a96a,
    latest: '2.1.2',
  },
  {
    id: 'fresh0001',
    slug: 'fresh-animations',
    type: 'resourcepack',
    title: 'Fresh Animations',
    author: 'FreshLX',
    description: 'Brings mobs to life with dynamic, expressive animations while keeping the vanilla look.',
    categories: ['realistic', 'decoration'],
    loaders: ['minecraft'],
    gameVersions: GAME_VERSIONS,
    downloads: 40200000,
    follows: 8100,
    color: 0x6fbf4f,
    latest: '1.9.3',
  },
  {
    id: 'faith0001',
    slug: 'faithful-32x',
    type: 'resourcepack',
    title: 'Faithful 32x',
    author: 'Faithful Team',
    description: 'A double-resolution take on the classic look, refined by the community for years.',
    categories: ['decoration', 'simplistic'],
    loaders: ['minecraft'],
    gameVersions: GAME_VERSIONS,
    downloads: 33800000,
    follows: 5400,
    color: 0x9ecb5a,
    latest: '2026.12',
  },
  {
    id: 'optess0001',
    slug: 'optimized-essentials',
    type: 'modpack',
    title: 'Optimized Essentials',
    author: 'Lapis Labs',
    description: 'Sodium, Lithium, Iris and friends — preconfigured for a smooth first launch.',
    categories: ['optimization'],
    loaders: ['fabric', 'quilt'],
    gameVersions: ['1.21.1'],
    downloads: 1200000,
    follows: 860,
    color: 0x3d6bff,
    latest: '1.2.0',
  },
  {
    id: 'gearworks0001',
    slug: 'gearworks',
    type: 'modpack',
    title: 'Gearworks: Create & Beyond',
    author: 'Forgeworks',
    description: 'A Create-centered tech adventure with trains, factories and a hand-tuned quest book.',
    categories: ['technology', 'adventure'],
    loaders: ['neoforge', 'forge'],
    gameVersions: ['1.20.1', '1.21.1'],
    downloads: 640000,
    follows: 410,
    color: 0xd4a24c,
    latest: '2.4.1',
  },
  {
    id: 'quiet0001',
    slug: 'the-quiet-cabin',
    type: 'modpack',
    title: 'The Quiet Cabin',
    author: 'Moss & Co.',
    description: 'Cozy survival with expanded farming, seasons and a soft, warm colour palette.',
    categories: ['adventure', 'food'],
    loaders: ['fabric'],
    gameVersions: ['1.21.1'],
    downloads: 310000,
    follows: 230,
    color: 0x6fae3c,
    latest: '1.0.4',
  }
);

const DEPENDENCIES: Record<string, { projectId: string; title: string; type: string }[]> = {
  YL57xq9U: [{ projectId: 'AANobbMI', title: 'Sodium', type: 'required' }],
  mOgUt4GM: [{ projectId: 'P7dR8mSH', title: 'Fabric API', type: 'required' }],
  '5ZwdcRci': [{ projectId: 'P7dR8mSH', title: 'Fabric API', type: 'required' }],
  uCdwusMi: [{ projectId: 'AANobbMI', title: 'Sodium', type: 'optional' }],
  '1bokaNcj': [{ projectId: 'cloth-config', title: 'Cloth Config API', type: 'optional' }],
  '9eGKb6K1': [{ projectId: 'P7dR8mSH', title: 'Fabric API', type: 'optional' }],
  'R2Xdbngy': [{ projectId: 'jei', title: 'Just Enough Items', type: 'optional' }],
};

function projectBody(item: CatalogItem): string {
  if (item.body) return item.body;
  if (item.type === 'modpack') {
    return `## About\n${item.description}\n\n### What's inside\n- A tested set of mods for **Minecraft ${item.gameVersions[0]}**\n- Preconfigured options, key binds and configs\n- Shader-ready (bring your own shader pack)\n\n### Notes\nThis modpack installs as a new instance. Required mods are downloaded from Modrinth with hash verification.\n\n> Tip: give the instance 4–6 GB of memory in its settings if you add more mods.`;
  }
  if (item.type === 'resourcepack' || item.type === 'shader') {
    return `## About\n${item.description}\n\n### Details\n- Resolution: **${item.type === 'shader' ? 'N/A' : '16x–32x'}**\n- Works with **Minecraft ${item.gameVersions[0]}** and nearby versions\n- ${item.type === 'shader' ? 'Requires Iris Shaders or OptiFine' : 'Drop it into your `resourcepacks` folder, then enable it in-game'}\n\n## Installation\nUse **Install** in Lapis Launcher to add it to an instance, or download it from Modrinth.\n\nIf anything looks wrong, try a fresh resource pack reload with **F3 + T** in-game.`;
  }
  return `## About\n${item.description}\n\n### Highlights\n- Built for **Minecraft ${item.gameVersions[0]}** with frequent updates\n- Works on the client with no extra setup\n- Designed to play well with other mods\n\n### Compatibility\n| Loader | Supported |\n| --- | --- |\n| Fabric | Yes |\n| Quilt | Yes |\n| NeoForge | ${item.loaders.includes('neoforge') ? 'Yes' : 'No'} |\n| Forge | ${item.loaders.includes('forge') ? 'Yes' : 'No'} |\n\n## Installation\nUse **Install** to add it to a modded instance. Required dependencies are resolved and installed automatically, and every file is checked against its hash.\n\n> Questions or bug reports? Use the links in the sidebar — most authors are happy to help.`;
}

function mkVersion(item: CatalogItem, index: number) {
  const versionNumber =
    index === 0
      ? item.latest
      : index === 1
        ? item.latest.replace(/(\d+)(?!.*\d)/, (n) => String(Math.max(0, Number(n) - 1)))
        : `${item.latest.split('+')[0]}.1`;
  const ext = item.type === 'mod' ? 'jar' : item.type === 'modpack' ? 'mrpack' : 'zip';
  const filename = `${item.slug}-${versionNumber.replace(/[^a-zA-Z0-9.+-]/g, '_')}.${ext}`;
  const loaders = item.type === 'mod' ? item.loaders.slice(0, 3) : item.type === 'modpack' ? item.loaders : ['minecraft'];
  const deps = (DEPENDENCIES[item.id] ?? []).map((d) => ({
    version_id: null,
    project_id: d.projectId,
    file_name: null,
    dependency_type: d.type,
  }));
  return {
    id: `${item.id}-v${index}`,
    project_id: item.id,
    name: `${item.title} ${versionNumber}`,
    version_number: versionNumber,
    changelog: index === 0 ? `- Updated for Minecraft ${item.gameVersions[0]}\n- Small fixes and translation updates` : null,
    date_published: iso(3 + index * 24),
    downloads: Math.round(item.downloads * (index === 0 ? 0.4 : index === 1 ? 0.3 : 0.2)),
    version_type: index === 0 ? 'release' : 'release',
    game_versions: index === 0 ? item.gameVersions : item.gameVersions.slice(0, Math.max(1, item.gameVersions.length - 1)),
    loaders,
    files: [
      {
        url: `https://cdn.modrinth.com/data/${item.id}/versions/mock/${encodeURIComponent(filename)}`,
        filename,
        primary: true,
        size: 240000 + index * 80000 + (item.type === 'modpack' ? 1800000 : 0),
        hashes: {
          sha1: '0123456789abcdef0123456789abcdef01234567',
          sha512: 'abcdef'.repeat(21) + 'abcd',
        },
        file_type: null,
      },
    ],
    dependencies: deps,
    featured: index === 0,
    status: 'approved',
  };
}

function hitFor(item: CatalogItem) {
  return {
    project_id: item.id,
    project_type: item.type,
    slug: item.slug,
    author: item.author,
    organization: null,
    title: item.title,
    description: item.description,
    categories: item.categories,
    display_categories: item.categories,
    versions: [item.latest],
    downloads: item.downloads,
    follows: item.follows,
    icon_url: null,
    date_created: iso(400),
    date_modified: iso(Math.round(Math.random() * 10) + 1),
    latest_version: item.latest,
    license: 'MIT',
    gallery: [],
    color: item.color,
    client_side: 'required',
    server_side: item.type === 'mod' ? 'optional' : 'unsupported',
  };
}

function projectFor(item: CatalogItem) {
  return {
    id: item.id,
    slug: item.slug,
    project_type: item.type,
    title: item.title,
    description: item.description,
    body: projectBody(item),
    published: iso(420),
    updated: iso(3),
    license: { id: 'MIT', name: 'MIT License', url: 'https://opensource.org/licenses/MIT' },
    downloads: item.downloads,
    followers: item.follows,
    categories: item.categories,
    additional_categories: [],
    game_versions: item.gameVersions,
    loaders: item.loaders,
    versions: [0, 1, 2].map((i) => `${item.id}-v${i}`),
    icon_url: null,
    issues_url: 'https://github.com/example/issues',
    source_url: 'https://github.com/example/repo',
    wiki_url: null,
    discord_url: null,
    gallery: [],
    color: item.color,
    client_side: 'required',
    server_side: item.type === 'mod' ? 'optional' : 'unsupported',
  };
}

// ---------------------------------------------------------------------------
// Versions mock data
// ---------------------------------------------------------------------------

const RELEASES: [string, number][] = [
  ['1.21.4', 2],
  ['1.21.3', 23],
  ['1.21.1', 40],
  ['1.21', 48],
  ['1.20.6', 62],
  ['1.20.4', 80],
  ['1.20.1', 96],
  ['1.19.4', 130],
  ['1.18.2', 180],
  ['1.16.5', 240],
  ['1.16.1', 270],
  ['1.12.2', 420],
  ['1.8.9', 520],
];

const SNAPSHOTS: [string, number][] = [
  ['26.1-snapshot-2', 1],
  ['26.1-snapshot-1', 8],
  ['25w46a', 15],
  ['25w45a', 22],
];

const OLD: [string, number][] = [
  ['1.7.10', 700],
  ['b1.7.3', 900],
  ['a1.2.6', 1100],
];

function versionSummaries(includeSnapshots: boolean): VersionSummary[] {
  const rel: VersionSummary[] = RELEASES.map(([id, days]) => ({
    id,
    type: 'release',
    url: `https://piston-meta.mojang.com/mc/game/${id}.json`,
    time: iso(days),
    releaseTime: iso(days),
    sha1: '0'.repeat(40),
    complianceLevel: 1,
  }));
  if (!includeSnapshots) return rel;
  const snaps: VersionSummary[] = SNAPSHOTS.map(([id, days]) => ({
    id,
    type: 'snapshot',
    url: `https://piston-meta.mojang.com/mc/game/${id}.json`,
    time: iso(days),
    releaseTime: iso(days),
    sha1: '0'.repeat(40),
    complianceLevel: 1,
  }));
  const old: VersionSummary[] = OLD.map(([id, days]) => ({
    id,
    type: id.startsWith('b') ? 'old_beta' : id.startsWith('a') ? 'old_alpha' : 'release',
    url: `https://piston-meta.mojang.com/mc/game/${id}.json`,
    time: iso(days),
    releaseTime: iso(days),
    sha1: '0'.repeat(40),
    complianceLevel: 0,
  }));
  return [...snaps, ...rel, ...old];
}

function loaderVersions(loader: string, mcVersion: string): LoaderVersionInfo[] {
  if (loader === 'vanilla') return [];
  if (loader === 'fabric') {
    return [
      { version: '0.16.9', stable: true },
      { version: '0.16.8', stable: true },
      { version: '0.16.5', stable: true },
      { version: '0.15.11', stable: true },
      { version: '0.17.0-beta.1', stable: false },
    ];
  }
  if (loader === 'quilt') {
    return [
      { version: '0.27.1', stable: true },
      { version: '0.27.0', stable: true },
      { version: '0.26.4', stable: true },
    ];
  }
  if (loader === 'neoforge') {
    if (mcVersion.startsWith('1.21.1')) {
      return [
        { version: '21.1.72', stable: true },
        { version: '21.1.68', stable: true },
        { version: '21.1.59', stable: true },
      ];
    }
    throw new ApiError('not-found', `NeoForge does not publish builds for Minecraft ${mcVersion}. Try 1.21.1.`);
  }
  if (loader === 'forge') {
    if (mcVersion === '1.20.1') {
      return [
        { version: '47.3.0', stable: true },
        { version: '47.2.0', stable: true },
        { version: '47.1.3', stable: true },
      ];
    }
    if (mcVersion === '1.20.4') {
      return [{ version: '49.0.50', stable: true }];
    }
    throw new ApiError('not-found', `Forge installer metadata was not found for Minecraft ${mcVersion}.`);
  }
  return [];
}

// ---------------------------------------------------------------------------
// Task simulation
// ---------------------------------------------------------------------------

const tasks: Record<string, TaskInfo> = {};
const taskTimers = new Map<string, number[]>();
const runningLaunch = new Map<string, { instanceId: string; accountId: string; timers: number[] }>();

function emitTask(info: TaskInfo) {
  emit('lapis://task', clone(info));
}

function emitProgress(p: ProgressUpdate) {
  emit('lapis://progress', clone(p));
}

function emitConsole(instanceId: string, stream: ConsoleEvent['stream'], line: string) {
  const ev: ConsoleEvent = { instanceId, stream, line, timestampMs: Date.now() };
  emit('lapis://console', ev);
}

function dataChanged(domain: string) {
  emit('lapis://data-changed', { domain });
}

interface TaskSimOptions {
  kind: string;
  label: string;
  instanceId?: string | null;
  durationMs?: number;
  totalBytes?: number;
  filesTotal?: number;
  stages?: { until: number; stage: string; label: string }[];
  onDone?: (taskId: string) => void;
}

function simulateTask(opts: TaskSimOptions): string {
  const taskId = uid(opts.kind);
  const instanceId = opts.instanceId ?? null;
  const info: TaskInfo = {
    id: taskId,
    kind: opts.kind,
    label: opts.label,
    instanceId,
    status: 'running',
    error: null,
    pid: null,
    createdAt: Math.floor(Date.now() / 1000),
    finishedAt: null,
  };
  tasks[taskId] = info;
  emitTask(info);

  const duration = opts.durationMs ?? 2200;
  const totalBytes = opts.totalBytes ?? 48_000_000;
  const filesTotal = opts.filesTotal ?? 420;
  const started = performance.now();
  const stages = opts.stages ?? [
    { until: 0.12, stage: 'download', label: 'Resolving version files' },
    { until: 1, stage: 'download', label: opts.label },
  ];
  const tickMs = 140;
  const ids: number[] = [];
  taskTimers.set(taskId, ids);

  const tick = () => {
    if (tasks[taskId]?.status !== 'running') {
      ids.forEach((id) => window.clearTimeout(id));
      return;
    }
    const t = Math.min(1, (performance.now() - started) / duration);
    const st = stages.find((s) => t < s.until) ?? stages[stages.length - 1];
    const bytesDone = Math.round(totalBytes * t);
    const speed = (totalBytes / (duration / 1000)) * (0.82 + Math.random() * 0.36);
    emitProgress({
      taskId,
      label: st.label,
      stage: st.stage,
      bytesDone,
      bytesTotal: totalBytes,
      filesDone: Math.round(filesTotal * t),
      filesTotal,
      currentFile:
        t < 0.98
          ? `libraries/net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9-${Math.floor(t * 40) + 1}.jar`
          : null,
      bytesPerSec: speed,
      etaSecs: t < 0.98 ? ((1 - t) * duration) / 1000 : 0,
      fraction: t,
      done: false,
      message: null,
    });
    if (t < 1) {
      ids.push(later(tick, tickMs));
    } else {
      emitProgress({
        taskId,
        label: opts.label,
        stage: 'done',
        bytesDone: totalBytes,
        bytesTotal: totalBytes,
        filesDone: filesTotal,
        filesTotal,
        currentFile: null,
        bytesPerSec: 0,
        etaSecs: 0,
        fraction: 1,
        done: true,
        message: null,
      });
      info.status = 'done';
      info.finishedAt = Math.floor(Date.now() / 1000);
      emitTask(info);
      taskTimers.delete(taskId);
      opts.onDone?.(taskId);
    }
  };
  ids.push(later(tick, 60));
  return taskId;
}

function finishLaunch(instanceId: string, exitCode: number | null, crashed: boolean, analysis: GameExit['analysis'] = null) {
  const running = runningLaunch.get(instanceId);
  if (running) {
    running.timers.forEach((id) => window.clearTimeout(id));
    runningLaunch.delete(instanceId);
  }
  const inst = instances.find((i) => i.id === instanceId);
  if (inst) {
    inst.lastPlayedAt = new Date().toISOString();
    inst.playtimeSecs += 3600;
  }
  const exit: GameExit = {
    instanceId,
    exitCode,
    crashed,
    analysis,
    crashReportPath: crashed ? '/mock/crash-reports/crash.txt' : null,
    latestLogPath: `/mock/instances/${instanceId}/logs/latest.log`,
    ranSecs: 3600,
  };
  emit('lapis://game-exit', exit);
  dataChanged('instances');
}

function simulateLaunch(instanceId: string, accountId: string): string {
  const inst = instances.find((i) => i.id === instanceId);
  if (!inst) throw new ApiError('not-found', 'Instance not found');
  const account = accounts.find((a) => a.id === accountId);
  const taskId = uid('launch');
  const info: TaskInfo = {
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
  tasks[taskId] = info;
  emitTask(info);
  const launchTimers: number[] = [];
  runningLaunch.set(instanceId, { instanceId, accountId, timers: launchTimers });
  const isHorizon = inst.edition === 'horizon';
  const isBedrock = inst.edition === 'bedrock';
  const isStoreEdition = isHorizon || isBedrock;

  emitConsole(
    instanceId,
    'system',
    isHorizon
      ? `Starting horizon-client directly (Horizon · Minecraft ${inst.mcVersion})…`
      : isBedrock
        ? `Opening Minecraft: Bedrock Edition from the Microsoft Store…`
        : `Preparing to launch ${inst.name} (Minecraft ${inst.mcVersion})…`
  );

  // Download check phase (Store editions need no downloads)
  const downStart = performance.now();
  const downDuration = isStoreEdition ? 450 : 3000;
  const downTick = () => {
    if (!runningLaunch.has(instanceId)) return;
    const t = Math.min(1, (performance.now() - downStart) / downDuration);
    emitProgress({
      taskId,
      label: isHorizon
        ? 'Checking Horizon install'
        : isBedrock
          ? 'Checking the Microsoft Store install'
          : t < 0.25
            ? 'Checking libraries and assets'
            : 'Downloading missing files',
      stage: 'download',
      bytesDone: Math.round(12_400_000 * t),
      bytesTotal: 12_400_000,
      filesDone: Math.round(38 * t),
      filesTotal: 38,
      currentFile:
        !isStoreEdition && t < 0.98
          ? 'assets/objects/1f/1f4a3c9e8b7d2a6c5e0f9b1d3a7c8e2f4b6d8a0c'
          : isHorizon
            ? 'horizon-client.exe'
            : isBedrock
              ? 'Microsoft.MinecraftUWP'
              : null,
      bytesPerSec: 8_200_000 * (0.9 + Math.random() * 0.2),
      etaSecs: (1 - t) * 1.5,
      fraction: t * 0.45,
      done: false,
      message: null,
    });
    if (t < 1) launchTimers.push(later(downTick, 120));
    else launchGame();
  };

  const launchGame = () => {
    if (!runningLaunch.has(instanceId)) return;
    emitProgress({
      taskId,
      label: isHorizon ? 'Starting Horizon' : isBedrock ? 'Opening Minecraft' : 'Starting Java',
      stage: 'launch',
      bytesDone: 12_400_000,
      bytesTotal: 12_400_000,
      filesDone: 38,
      filesTotal: 38,
      currentFile: null,
      bytesPerSec: 0,
      etaSecs: 0,
      fraction: 0.85,
      done: false,
      message: null,
    });
    launchTimers.push(
      later(() => {
        if (!runningLaunch.has(instanceId)) return;
        emitProgress({
          taskId,
          label: 'Launching',
          stage: 'done',
          bytesDone: 12_400_000,
          bytesTotal: 12_400_000,
          filesDone: 38,
          filesTotal: 38,
          currentFile: null,
          bytesPerSec: 0,
          etaSecs: 0,
          fraction: 1,
          done: true,
          message: null,
        });
        info.status = 'done';
        info.pid = 24188;
        info.finishedAt = Math.floor(Date.now() / 1000);
        emitTask(info);

        const you = account?.username ?? 'Player';
        const lines = (isHorizon ? HORIZON_LOG : isBedrock ? BEDROCK_LOG : LOG_SAMPLE).map((l) =>
          l.replace('LapisPlayer', you)
        );
        // Game log starts up over ~2.5 s
        lines.slice(0, 12).forEach((line, i) => {
          launchTimers.push(later(() => runningLaunch.has(instanceId) && emitConsole(instanceId, 'stdout', line), i * 110));
        });
        lines.slice(12, 24).forEach((line, i) => {
          launchTimers.push(
            later(() => {
              if (!runningLaunch.has(instanceId)) return;
              const isErr = line.includes('/ERROR]');
              emitConsole(instanceId, isErr ? 'stderr' : 'stdout', line);
            }, 1400 + i * 150)
          );
        });
        lines.slice(24).forEach((line, i) => {
          launchTimers.push(later(() => runningLaunch.has(instanceId) && emitConsole(instanceId, 'stdout', line), 4200 + i * 420));
        });
        // Game keeps running until the user stops it (or auto-exits after 90 s)
        launchTimers.push(
          later(() => {
            if (runningLaunch.has(instanceId)) finishLaunch(instanceId, 0, false);
          }, 90000)
        );
      }, 550)
    );
  };

  launchTimers.push(later(downTick, 240));
  return taskId;
}

// ---------------------------------------------------------------------------
// Command handler
// ---------------------------------------------------------------------------

function editionCatalog(): EditionInfo[] {
  return [
    {
      id: 'java',
      displayName: 'Minecraft: Java Edition',
      experimental: false,
      available: true,
      implemented: true,
      state: 'ready',
      detail: null,
      version: null,
      mcVersion: null,
      gamePath: null,
      resourcesPath: null,
      gameHome: null,
    },
    {
      id: 'horizon',
      displayName: 'Horizon',
      experimental: true,
      available: true,
      implemented: true,
      state: 'ready',
      detail: 'Horizon v0.2.97 · Minecraft 26.3',
      version: 'v0.2.97',
      mcVersion: '26.3',
      gamePath:
        'C:\\Users\\Player\\AppData\\Roaming\\horizon-launcher\\versions\\v0.2.97\\horizon-client.exe',
      resourcesPath:
        'C:\\Users\\Player\\AppData\\Roaming\\horizon-launcher\\versions\\v0.2.97\\.local\\horizon-client\\26.3',
      gameHome: 'C:\\Users\\Player\\AppData\\Roaming\\horizon',
    },
    {
      id: 'bedrock',
      displayName: 'Minecraft: Bedrock Edition',
      experimental: true,
      available: true,
      implemented: true,
      state: 'ready',
      detail: 'Minecraft: Bedrock Edition 1.21.50.7 from the Microsoft Store',
      version: '1.21.50.7',
      mcVersion: null,
      gamePath: null,
      resourcesPath: null,
      gameHome: null,
    },
  ];
}

export async function mockInvoke(cmd: string, args?: Record<string, unknown>): Promise<unknown> {
  switch (cmd) {
    // ---- bootstrap & settings ----
    case 'bootstrap': {
      const info: BootstrapInfo = {
        displayName: 'Lapis Launcher',
        version: '0.1.0',
        disclaimer: en.footer.disclaimer,
        settings: clone(settings),
        accounts: clone(accounts),
        offlineUnlocked: true,
        devOfflineUnlock: false,
        offlineVerifiedAt: accounts.find((a) => a.kind === 'microsoft')?.verifiedAt ?? null,
        msConfigured: true,
        instances: clone(instances),
        paths: {
          dataDir: 'C:\\Users\\Player\\AppData\\Roaming\\dev.lapislauncher.app',
          configDir: 'C:\\Users\\Player\\AppData\\Roaming\\dev.lapislauncher.app\\config',
          cacheDir: 'C:\\Users\\Player\\AppData\\Local\\dev.lapislauncher.app\\cache',
          portable: false,
          dbPath: 'C:\\Users\\Player\\AppData\\Roaming\\dev.lapislauncher.app\\lapis.db',
        },
        java: clone(javaInstalls),
        editions: editionCatalog(),
        offlineWarnings: [
          en.accounts.warnings.online,
          en.accounts.warnings.identity,
          en.accounts.warnings.services,
          en.accounts.warnings.support,
        ],
        themes: ['lapis', 'midnight', 'ember', 'daylight'],
        animationLevels: ['full', 'reduced', 'off'],
        jvmPresets: ['balanced', 'low-memory', 'performance'],
      };
      return info;
    }
    case 'list_editions':
      return editionCatalog();
    case 'get_settings':
      return clone(settings);
    case 'update_settings': {
      settings = clone(arg<Settings>(args, 'settings'));
      dataChanged('settings');
      return clone(settings);
    }
    case 'detect_java':
      return clone(javaInstalls);

    // ---- versions & loaders ----
    case 'list_versions':
      return versionSummaries(Boolean(arg<boolean>(args, 'includeSnapshots')));
    case 'list_loader_versions':
      return loaderVersions(String(arg<string>(args, 'loader')), String(arg<string>(args, 'mcVersion')));

    // ---- accounts ----
    case 'accounts_overview':
      return {
        accounts: clone(accounts),
        offlineUnlocked: accounts.some((a) => a.kind === 'microsoft' && a.ownsGame && a.verifiedAt),
        devOfflineUnlock: false,
        offlineVerifiedAt: accounts.find((a) => a.kind === 'microsoft')?.verifiedAt ?? null,
      };
    case 'ms_login_start':
      return {
        deviceCode: 'mock-device-code',
        userCode: 'K7Q9-XP2M',
        verificationUri: 'https://www.microsoft.com/link',
        expiresIn: 900,
        interval: 2,
        message: 'To sign in, open the page and enter the code shown in the launcher.',
      };
    case 'ms_login_poll': {
      const code = String(arg<string>(args, 'deviceCode') ?? '');
      pollCount += 1;
      if (pollCount < 3) return { status: 'pending' };
      pollCount = 0;
      let acc = accounts.find((a) => a.username === 'CraftedByAlex');
      if (!acc) {
        acc = {
          id: '6f1c2a4e-3b7d-4e9a-8c1f-2d5b7a9c0e31',
          kind: 'microsoft',
          username: 'CraftedByAlex',
          uuid: '6f1c2a4e-3b7d-4e9a-8c1f-2d5b7a9c0e31',
          skinUrl: null,
          skinPath: null,
          ownsGame: true,
          verifiedAt: new Date().toISOString(),
          createdAt: new Date().toISOString(),
        };
        accounts.push(acc);
        dataChanged('accounts');
      }
      return { status: 'complete', account: clone(acc), code };
    }
    case 'add_offline_account': {
      const username = String(arg<string>(args, 'username') ?? '');
      if (!/^[A-Za-z0-9_]{3,16}$/.test(username)) {
        throw new ApiError('invalid-input', 'Username must be 3–16 characters: letters, numbers and underscores.');
      }
      if (accounts.some((a) => a.username.toLowerCase() === username.toLowerCase())) {
        throw new ApiError('invalid-input', 'An account with that username already exists.');
      }
      const uuid = username.toLowerCase() === 'alex' ? OFFLINE_UUID_ALEX : uid('offline').padEnd(36, '0').slice(0, 36);
      const acc: Account = {
        id: uuid,
        kind: 'offline',
        username,
        uuid,
        skinUrl: null,
        skinPath: null,
        ownsGame: false,
        verifiedAt: null,
        createdAt: new Date().toISOString(),
      };
      accounts.push(acc);
      dataChanged('accounts');
      return clone(acc);
    }
    case 'rename_offline_account': {
      const id = String(arg<string>(args, 'id'));
      const username = String(arg<string>(args, 'username') ?? '');
      const acc = accounts.find((a) => a.id === id);
      if (!acc) throw new ApiError('not-found', 'Account not found');
      if (!/^[A-Za-z0-9_]{3,16}$/.test(username)) {
        throw new ApiError('invalid-input', 'Username must be 3–16 characters: letters, numbers and underscores.');
      }
      acc.username = username;
      dataChanged('accounts');
      return clone(acc);
    }
    case 'set_offline_skin': {
      const id = String(arg<string>(args, 'id'));
      const acc = accounts.find((a) => a.id === id);
      if (!acc) throw new ApiError('not-found', 'Account not found');
      acc.skinPath = (arg<string | null>(args, 'skinPath') ?? null) as string | null;
      dataChanged('accounts');
      return clone(acc);
    }
    case 'refresh_account': {
      const id = String(arg<string>(args, 'id'));
      const acc = accounts.find((a) => a.id === id);
      if (!acc) throw new ApiError('not-found', 'Account not found');
      acc.verifiedAt = new Date().toISOString();
      acc.ownsGame = true;
      dataChanged('accounts');
      return clone(acc);
    }
    case 'remove_account': {
      const id = String(arg<string>(args, 'id'));
      const idx = accounts.findIndex((a) => a.id === id);
      if (idx >= 0) accounts.splice(idx, 1);
      dataChanged('accounts');
      return null;
    }

    // ---- instances ----
    case 'list_instances':
      return clone([...instances].sort((a, b) => a.sortOrder - b.sortOrder));
    case 'get_instance': {
      const inst = instances.find((i) => i.id === arg<string>(args, 'id'));
      if (!inst) throw new ApiError('not-found', 'Instance not found');
      return clone(inst);
    }
    case 'create_instance': {
      const req = arg<Record<string, unknown>>(args, 'request') ?? {};
      const edition = String(req.edition ?? 'java');
      const isHorizon = edition === 'horizon';
      const isBedrock = edition === 'bedrock';
      const isStoreEdition = isHorizon || isBedrock;
      const loader = isStoreEdition ? 'vanilla' : ((req.loader as LoaderKind) ?? 'vanilla');
      const now = new Date().toISOString();
      const inst = mkInstance({
        id: uid('inst'),
        edition,
        name: String(req.name ?? 'New instance'),
        mcVersion: isHorizon ? '26.3' : isBedrock ? '1.21.50.7' : String(req.mcVersion ?? '1.21.1'),
        loader,
        loaderVersion: isStoreEdition ? null : ((req.loaderVersion as string | null) ?? null),
        icon: (req.icon as string | null) ?? null,
        accent: (req.accent as string | null) ?? null,
        memoryMb: Number(req.memoryMb ?? settings.defaultMemoryMb),
        jvmPreset: String(req.jvmPreset ?? settings.jvmPreset),
        group: (req.group as string | null) || null,
        createdAt: now,
        sortOrder: instances.reduce((m, i) => Math.max(m, i.sortOrder), 0) + 1,
      });
      instances.push(inst);
      dataChanged('instances');
      return clone(inst);
    }
    case 'update_instance': {
      const updated = clone(arg<Instance>(args, 'instance'));
      const idx = instances.findIndex((i) => i.id === updated.id);
      if (idx < 0) throw new ApiError('not-found', 'Instance not found');
      const existing = instances[idx];
      if (existing.mcVersion !== updated.mcVersion || existing.loader !== updated.loader) {
        updated.resolvedVersionId = null;
      }
      updated.lastPlayedAt = existing.lastPlayedAt;
      updated.playtimeSecs = existing.playtimeSecs;
      updated.createdAt = existing.createdAt;
      updated.sortOrder = existing.sortOrder;
      instances[idx] = updated;
      dataChanged('instances');
      return clone(updated);
    }
    case 'delete_instance': {
      const id = String(arg<string>(args, 'id'));
      const idx = instances.findIndex((i) => i.id === id);
      if (idx >= 0) instances.splice(idx, 1);
      dataChanged('instances');
      return null;
    }
    case 'duplicate_instance': {
      const id = String(arg<string>(args, 'id'));
      const src = instances.find((i) => i.id === id);
      if (!src) throw new ApiError('not-found', 'Instance not found');
      const copy: Instance = {
        ...clone(src),
        id: uid('inst'),
        name: (arg<string | null>(args, 'name') as string | null) ?? `${src.name} copy`,
        createdAt: new Date().toISOString(),
        lastPlayedAt: null,
        playtimeSecs: 0,
        favorite: false,
        sortOrder: instances.reduce((m, i) => Math.max(m, i.sortOrder), 0) + 1,
      };
      instances.push(copy);
      if (mods[id]) mods[copy.id] = clone(mods[id]);
      dataChanged('instances');
      return clone(copy);
    }
    case 'reorder_instances': {
      const ids = arg<string[]>(args, 'orderedIds') ?? [];
      ids.forEach((id, i) => {
        const inst = instances.find((x) => x.id === id);
        if (inst) inst.sortOrder = i;
      });
      return null;
    }
    case 'export_instance': {
      const inst = instances.find((i) => i.id === arg<string>(args, 'instanceId'));
      return {
        path: String(arg<string>(args, 'dest') ?? 'export.zip'),
        files: 142 + (inst?.loader === 'vanilla' ? 0 : 26),
        bytes: 96_438_211,
      };
    }
    case 'import_archive': {
      const path = String(arg<string>(args, 'path') ?? 'import.zip');
      const isMrpack = path.toLowerCase().endsWith('.mrpack');
      const now = new Date().toISOString();
      const inst = mkInstance({
        id: uid('inst'),
        name: isMrpack ? 'Imported Modpack' : 'Imported Instance',
        icon: isMrpack ? '📦' : '📥',
        accent: isMrpack ? '#8b7bff' : '#3d6bff',
        mcVersion: '1.21.1',
        loader: isMrpack ? 'fabric' : 'fabric',
        loaderVersion: '0.16.9',
        favorite: false,
        createdAt: now,
        sortOrder: instances.reduce((m, i) => Math.max(m, i.sortOrder), 0) + 1,
        resolvedVersionId: isMrpack ? 'fabric-loader-0.16.9-1.21.1' : null,
      });
      instances.push(inst);
      dataChanged('instances');
      return clone(inst);
    }
    case 'import_prism_folder': {
      const inst = mkInstance({
        id: uid('inst'),
        name: 'Prism Import',
        icon: '📥',
        accent: '#8b7bff',
        mcVersion: '1.21.1',
        loader: 'fabric',
        loaderVersion: '0.16.9',
        createdAt: new Date().toISOString(),
        sortOrder: instances.reduce((m, i) => Math.max(m, i.sortOrder), 0) + 1,
      });
      instances.push(inst);
      dataChanged('instances');
      return clone(inst);
    }
    case 'install_instance': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const inst = instances.find((i) => i.id === instanceId);
      if (!inst) throw new ApiError('not-found', 'Instance not found');
      if (inst.edition === 'horizon' || inst.edition === 'bedrock') {
        const store = inst.edition === 'bedrock';
        return simulateTask({
          kind: 'install',
          label: `Checking ${inst.name}`,
          instanceId,
          durationMs: 280,
          totalBytes: 0,
          filesTotal: 1,
          stages: [
            {
              until: 1,
              stage: 'done',
              label: store
                ? 'Microsoft Store install is already available'
                : 'Horizon install is already prepared',
            },
          ],
          onDone: () => {},
        });
      }
      return simulateTask({
        kind: 'install',
        label: `Installing ${inst.name}`,
        instanceId,
        durationMs: 2400,
        totalBytes: 186_000_000,
        filesTotal: 1284,
        stages: [
          { until: 0.1, stage: 'prepare', label: 'Resolving version files' },
          { until: 0.72, stage: 'download', label: 'Downloading game files' },
          { until: 0.86, stage: 'download', label: 'Downloading assets' },
          { until: 1, stage: 'extract', label: 'Extracting natives' },
        ],
        onDone: () => {
          inst.resolvedVersionId =
            inst.loader === 'vanilla'
              ? inst.mcVersion
              : `${inst.loader}-${inst.loaderVersion ?? 'latest'}-${inst.mcVersion}`;
          dataChanged('instances');
        },
      });
    }
    case 'launch_instance': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const accountId = String(arg<string>(args, 'accountId'));
      return simulateLaunch(instanceId, accountId);
    }
    case 'kill_game': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const inst = instances.find((i) => i.id === instanceId);
      if (inst?.edition === 'bedrock') return null;
      if (runningLaunch.has(instanceId)) {
        emitConsole(instanceId, 'system', 'Stop requested — closing the game…');
        finishLaunch(instanceId, 0, false);
      }
      return null;
    }
    case 'cancel_task': {
      const taskId = String(arg<string>(args, 'taskId'));
      const info = tasks[taskId];
      if (info && info.status === 'running') {
        (taskTimers.get(taskId) ?? []).forEach((id) => window.clearTimeout(id));
        taskTimers.delete(taskId);
        if (info.kind === 'launch' && info.instanceId && runningLaunch.has(info.instanceId)) {
          finishLaunch(info.instanceId, 0, false);
        }
        info.status = 'cancelled';
        info.finishedAt = Math.floor(Date.now() / 1000);
        emitTask(info);
      }
      return null;
    }
    case 'list_tasks':
      return clone(Object.values(tasks));

    // ---- mods ----
    case 'list_mods': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      return clone(mods[instanceId] ?? []);
    }
    case 'set_mod_enabled': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const filename = String(arg<string>(args, 'filename'));
      const enabled = Boolean(arg<boolean>(args, 'enabled'));
      const list = mods[instanceId] ?? [];
      const target = list.find((m) => m.filename === filename || stripDisabled(m.filename) === stripDisabled(filename));
      if (!target) throw new ApiError('not-found', 'Mod not found');
      target.enabled = enabled;
      target.filename = enabled ? stripDisabled(target.filename) : ensureDisabled(target.filename);
      dataChanged('mods');
      return clone(target);
    }
    case 'remove_mod': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const filename = String(arg<string>(args, 'filename'));
      const list = mods[instanceId] ?? [];
      mods[instanceId] = list.filter((m) => m.filename !== filename && stripDisabled(m.filename) !== stripDisabled(filename));
      dataChanged('mods');
      return null;
    }
    case 'install_mod': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const projectId = String(arg<string>(args, 'projectId'));
      const versionId = (arg<string | null>(args, 'versionId') ?? null) as string | null;
      const inst = instances.find((i) => i.id === instanceId);
      if (!inst) throw new ApiError('not-found', 'Instance not found');
      const item = catalog.find((c) => c.id === projectId || c.slug === projectId);
      if (!item) throw new ApiError('not-found', 'Project not found on Modrinth');
      const list = mods[instanceId] ?? (mods[instanceId] = []);
      const result: ModInstallResult = { installed: [], alreadyPresent: [] };

      const UPDATE_VERSIONS: Record<string, string> = {
        gvQqBUqZ: '0.15.0+mc1.21.1',
        mOgUt4GM: '11.0.4',
      };
      const isUpdate = !!versionId && versionId.endsWith('-vUpd');
      let versionNumber = item.latest;
      if (isUpdate) {
        versionNumber = UPDATE_VERSIONS[item.id] ?? item.latest;
      } else if (versionId?.includes('-v')) {
        const v = mkVersion(item, Number(versionId.split('-v').pop() ?? 0));
        versionNumber = v.version_number;
      }

      const addOne = (entry: CatalogItem, ver: string) => {
        if (list.some((m) => m.projectId === entry.id || stripDisabled(m.filename) === `${entry.slug}-${ver}.jar`)) {
          result.alreadyPresent.push(entry.title);
          return;
        }
        const m = mkMod(`${entry.slug}-${ver}.jar`, entry.id, entry.id, entry.title, ver);
        list.push(m);
        result.installed.push(clone(m));
      };

      const deps = (DEPENDENCIES[item.id] ?? []).filter((d) => d.type === 'required');
      for (const d of deps) {
        const depItem = catalog.find((c) => c.id === d.projectId || c.slug === d.projectId);
        if (depItem) addOne(depItem, depItem.latest);
      }
      addOne(item, versionNumber);

      simulateTask({
        kind: 'mod',
        label: `Installing ${item.title}`,
        instanceId,
        durationMs: 900,
        totalBytes: 2_400_000,
        filesTotal: Math.max(1, result.installed.length),
        stages: [{ until: 1, stage: 'download', label: `Installing ${item.title}` }],
        onDone: () => {
          // If the version was updated, replace the old entry in place.
          if (isUpdate) {
            const idx = list.findIndex((m) => m.projectId === item.id);
            if (idx >= 0) {
              list[idx] = {
                ...list[idx],
                versionNumber,
                versionId: versionId,
                filename: `${item.slug}-${versionNumber}.jar`,
              };
              result.installed = [clone(list[idx])];
            }
          }
          dataChanged('mods');
        },
      });
      return result;
    }
    case 'install_extra_file': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const projectId = String(arg<string>(args, 'projectId'));
      const folder = String(arg<string>(args, 'folder')) as keyof ExtraFiles;
      const versionId = (arg<string | null>(args, 'versionId') ?? null) as string | null;
      const item = catalog.find((c) => c.id === projectId || c.slug === projectId);
      if (!item) throw new ApiError('not-found', 'Project not found on Modrinth');
      const versionNumber = versionId?.includes('-v')
        ? mkVersion(item, Number(versionId.split('-v').pop() ?? 0)).version_number
        : item.latest;
      const filename = `${item.slug}-${versionNumber}.zip`;
      const ex = extras[instanceId] ?? (extras[instanceId] = { resourcepacks: [], saves: [], screenshots: [], shaderpacks: [] });
      simulateTask({
        kind: 'mod',
        label: `Installing ${item.title}`,
        instanceId,
        durationMs: 1000,
        totalBytes: 8_400_000,
        filesTotal: 1,
        stages: [{ until: 1, stage: 'download', label: `Downloading ${item.title}` }],
        onDone: () => {
          ex[folder] = [pack(filename, 8_388_608, 0), ...ex[folder].filter((f) => f.name !== filename)];
          dataChanged('files');
        },
      });
      return {
        filename,
        projectId: item.id,
        versionId: versionId ?? `${item.id}-v0`,
        name: item.title,
        versionNumber,
        sha1: '0123456789abcdef0123456789abcdef01234567',
        enabled: true,
        source: 'modrinth',
        installedAt: new Date().toISOString(),
      } satisfies InstalledMod;
    }
    case 'install_modpack': {
      const projectId = String(arg<string>(args, 'projectId'));
      const item = catalog.find((c) => c.id === projectId || c.slug === projectId);
      if (!item) throw new ApiError('not-found', 'Project not found on Modrinth');
      const inst = mkInstance({
        id: uid('inst'),
        name: item.title,
        icon: '📦',
        accent: `#${item.color.toString(16).padStart(6, '0')}`,
        mcVersion: item.gameVersions[0],
        loader: (item.loaders[0] as LoaderKind) ?? 'fabric',
        loaderVersion: item.loaders[0] === 'fabric' ? '0.16.9' : item.loaders[0] === 'neoforge' ? '21.1.72' : item.loaders[0] === 'forge' ? '47.3.0' : '0.27.1',
        memoryMb: 6144,
        group: 'Modpacks',
        createdAt: new Date().toISOString(),
        sortOrder: instances.reduce((m, i) => Math.max(m, i.sortOrder), 0) + 1,
        resolvedVersionId: `${item.loaders[0]}-${item.loaders[0] === 'fabric' ? '0.16.9' : item.loaders[0] === 'neoforge' ? '21.1.72' : 'latest'}-${item.gameVersions[0]}`,
      });
      instances.push(inst);
      simulateTask({
        kind: 'modpack',
        label: `Installing ${item.title}`,
        instanceId: inst.id,
        durationMs: 2000,
        totalBytes: 64_000_000,
        filesTotal: 24,
        stages: [
          { until: 0.2, stage: 'prepare', label: 'Reading modrinth.index.json' },
          { until: 0.85, stage: 'download', label: `Downloading files for ${item.title}` },
          { until: 1, stage: 'extract', label: 'Applying overrides' },
        ],
        onDone: () => {
          mods[inst.id] = [
            mkMod('fabric-api-0.110.5+1.21.1.jar', 'P7dR8mSH', 'P7dR8mSH', 'Fabric API', '0.110.5+1.21.1'),
            mkMod('sodium-fabric-0.6.5+mc1.21.1.jar', 'AANobbMI', 'AANobbMI', 'Sodium', '0.6.5+mc1.21.1'),
            mkMod('lithium-fabric-0.14.2+mc1.21.1.jar', 'gvQqBUqZ', 'gvQqBUqZ', 'Lithium', '0.14.2+mc1.21.1'),
            mkMod('iris-fabric-1.8.1+mc1.21.1.jar', 'YL57xq9U', 'YL57xq9U', 'Iris Shaders', '1.8.1+mc1.21.1'),
          ];
          dataChanged('instances');
          dataChanged('mods');
        },
      });
      return clone(inst);
    }
    case 'check_mod_updates': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const list = mods[instanceId] ?? [];
      const updates: ModUpdate[] = [];
      const lithium = list.find((m) => m.projectId === 'gvQqBUqZ');
      if (lithium && lithium.versionNumber !== '0.15.0+mc1.21.1') {
        updates.push({
          filename: lithium.filename,
          projectId: 'gvQqBUqZ',
          name: 'Lithium',
          currentVersionId: lithium.versionId,
          latestVersionId: 'gvQqBUqZ-vUpd',
          latestVersionNumber: '0.15.0+mc1.21.1',
          latestFilename: 'lithium-fabric-0.15.0+mc1.21.1.jar',
          changelog: '- Improved chunk ticking performance\n- Fixed a rare item merge bug',
        });
      }
      const menus = list.find((m) => m.projectId === 'mOgUt4GM');
      if (menus && menus.versionNumber !== '11.0.4') {
        updates.push({
          filename: menus.filename,
          projectId: 'mOgUt4GM',
          name: 'Mod Menu',
          currentVersionId: menus.versionId,
          latestVersionId: 'mOgUt4GM-vUpd',
          latestVersionNumber: '11.0.4',
          latestFilename: 'modmenu-11.0.4.jar',
          changelog: null,
        });
      }
      return updates;
    }

    // ---- modrinth ----
    case 'modrinth_search': {
      const req = (arg<Record<string, unknown>>(args, 'request') ?? {}) as Record<string, unknown>;
      const q = String(req.query ?? '').trim().toLowerCase();
      const type = String(req.projectType ?? 'mod');
      const gameVersion = (req.gameVersion as string | null) || null;
      const loader = (req.loader as string | null) || null;
      const category = (req.category as string | null) || null;
      const index = String(req.index ?? 'relevance');
      const offset = Number(req.offset ?? 0);
      const limit = Number(req.limit ?? 20);
      let items = catalog.filter((c) => c.type === type);
      if (q) {
        items = items.filter((c) =>
          [c.title, c.description, c.author, c.slug, ...c.categories].join(' ').toLowerCase().includes(q)
        );
      }
      if (gameVersion) {
        if (type === 'shader' || type === 'resourcepack') {
          // packs usually work across nearby versions; keep everything
        } else items = items.filter((c) => c.gameVersions.includes(gameVersion));
      }
      if (loader && type !== 'resourcepack' && type !== 'shader') {
        items = items.filter((c) => c.loaders.includes(loader));
      }
      if (category) items = items.filter((c) => c.categories.includes(category));
      if (index === 'downloads') items = [...items].sort((a, b) => b.downloads - a.downloads);
      else if (index === 'follows') items = [...items].sort((a, b) => b.follows - a.follows);
      const total = items.length;
      const page = items.slice(offset, offset + limit).map(hitFor);
      return { hits: page, offset, limit, total_hits: total };
    }
    case 'modrinth_project': {
      const id = String(arg<string>(args, 'id'));
      const item = catalog.find((c) => c.id === id || c.slug === id);
      if (!item) throw new ApiError('not-found', 'Project not found on Modrinth');
      return projectFor(item);
    }
    case 'modrinth_versions': {
      const projectId = String(arg<string>(args, 'projectId'));
      const loader = (arg<string | null>(args, 'loader') ?? null) as string | null;
      const gameVersion = (arg<string | null>(args, 'gameVersion') ?? null) as string | null;
      const item = catalog.find((c) => c.id === projectId || c.slug === projectId);
      if (!item) throw new ApiError('not-found', 'Project not found on Modrinth');
      let versions = [0, 1, 2].map((i) => mkVersion(item, i));
      if (gameVersion) versions = versions.filter((v) => v.game_versions.includes(gameVersion));
      if (loader) versions = versions.filter((v) => v.loaders.includes(loader) || item.type === 'resourcepack');
      return versions;
    }

    // ---- logs & files ----
    case 'list_instance_logs': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      return savedLogs(instanceId);
    }
    case 'read_instance_log': {
      const name = String(arg<string>(args, 'name'));
      if (name.startsWith('crash-reports/')) {
        return [
          '---- Minecraft Crash Report ----',
          '// Who set us up the TNT?',
          '',
          'Time: 2026-12-07 18:42:11',
          'Description: Rendering screen',
          '',
          'java.lang.NoClassDefFoundError: Could not initialize class org.lwjgl.opengl.GL',
          '\tat net.minecraft.client.renderer.OpenGlHelper.init(OpenGlHelper.java:112)',
          '\tat net.minecraft.client.Minecraft.startGame(Minecraft.java:812)',
          '',
          'A detailed walkthrough of the error, its code path and all known details is as follows:',
          '---------------------------------------------------------------------------------------',
          '',
          '-- System Details --',
          'Details:',
          '\tMinecraft Version: 1.8.9',
          '\tJava Version: 21.0.5, Eclipse Adoptium',
          '\tOperating System: Windows 11 10.0 (amd64)',
          '\tOpenGL: No context (driver not initialised with legacy compatibility)',
        ].join('\n');
      }
      const you = accounts.find((a) => a.kind === 'microsoft')?.username ?? 'Player';
      const sample = String(arg<string>(args, 'instanceId')) === 'inst-horizon' ? HORIZON_LOG : LOG_SAMPLE;
      return sample.map((l) => l.replace('LapisPlayer', you)).join('\n');
    }
    case 'list_instance_files': {
      const instanceId = String(arg<string>(args, 'instanceId'));
      const folder = String(arg<string>(args, 'folder')) as keyof ExtraFiles;
      const ex = extras[instanceId];
      if (ex) return clone(ex[folder] ?? []);
      if (folder === 'saves' && (instanceId === 'inst-neoforge' || instanceId === 'inst-gearworks')) {
        return [{ name: 'Factory World', path: '/mock/saves/Factory World', isDir: true, size: 0, modifiedMs: NOW - 4 * 86400000 }];
      }
      if (folder === 'saves' && instanceId === 'inst-horizon') {
        return [{ name: 'New World', path: '/mock/horizon/saves/New World', isDir: true, size: 0, modifiedMs: NOW - 86400000 }];
      }
      return [];
    }
    case 'open_instance_folder':
    case 'open_data_file':
    case 'open_external':
      return null;

    default:
      console.warn('[mock] unhandled command:', cmd, args);
      throw new ApiError('unknown-command', `Unknown command: ${cmd}`);
  }
}

let pollCount = 0;

function stripDisabled(name: string): string {
  return name.endsWith('.disabled') ? name.slice(0, -'.disabled'.length) : name;
}
function ensureDisabled(name: string): string {
  return name.endsWith('.disabled') ? name : `${name}.disabled`;
}

// ---------------------------------------------------------------------------
// Dialog mocks
// ---------------------------------------------------------------------------

export function mockOpenDialog(filters?: { name: string; extensions: string[] }[]): string | null {
  const exts = (filters ?? []).flatMap((f) => f.extensions.map((e) => e.toLowerCase()));
  if (exts.includes('mrpack')) return 'C:\\Users\\Player\\Downloads\\optimized-essentials-1.2.0.mrpack';
  if (exts.includes('zip')) return 'C:\\Users\\Player\\Documents\\Fabulous World.lapis.zip';
  if (exts.includes('png')) return 'C:\\Users\\Player\\Pictures\\skins\\custom-skin.png';
  return 'C:\\Users\\Player\\Downloads\\example.jar';
}

export function mockSaveDialog(defaultPath?: string): string | null {
  return `C:\\Users\\Player\\Documents\\${defaultPath || 'instance.lapis.zip'}`;
}

/** Exposed for tests/debug: reset mock state timers. */
export function mockCleanup() {
  timers.forEach((id) => window.clearTimeout(id));
  timers.length = 0;
  runningLaunch.clear();
}
