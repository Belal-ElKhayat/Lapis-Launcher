/**
 * TypeScript mirrors of the Rust types returned by Tauri commands.
 * Commands in `src-tauri/src/commands.rs` use camelCase; Modrinth API models
 * (`Project`, `Version`, `SearchResponse`, ...) keep the API's snake_case.
 */

export type AccountKind = 'microsoft' | 'offline';

export interface Account {
  id: string;
  kind: AccountKind;
  username: string;
  uuid: string;
  skinUrl: string | null;
  skinPath: string | null;
  ownsGame: boolean;
  verifiedAt: string | null;
  createdAt: string;
}

export type LoaderKind = 'vanilla' | 'fabric' | 'quilt' | 'neoforge' | 'forge';
export const LOADERS: LoaderKind[] = ['vanilla', 'fabric', 'quilt', 'neoforge', 'forge'];

export interface Resolution {
  width: number;
  height: number;
}

export interface Instance {
  id: string;
  name: string;
  icon: string | null;
  accent: string | null;
  edition: string;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion: string | null;
  javaPath: string | null;
  javaMajor: number | null;
  memoryMb: number;
  minMemoryMb: number | null;
  jvmPreset: string;
  jvmArgs: string[];
  resolution: Resolution | null;
  fullscreen: boolean;
  createdAt: string;
  lastPlayedAt: string | null;
  playtimeSecs: number;
  notes: string;
  tags: string[];
  favorite: boolean;
  group: string | null;
  sortOrder: number;
  resolvedVersionId: string | null;
}

export interface CreateInstanceRequest {
  edition?: string | null;
  name: string;
  mcVersion: string;
  loader: LoaderKind;
  loaderVersion?: string | null;
  icon?: string | null;
  accent?: string | null;
  memoryMb?: number | null;
  jvmPreset?: string | null;
  group?: string | null;
}

export interface Settings {
  theme: string;
  accent: string | null;
  animations: string;
  defaultMemoryMb: number;
  jvmPreset: string;
  downloadConcurrency: number;
  defaultJavaPath: string | null;
  showSnapshots: boolean;
  experimentalEditions: boolean;
  hideOnLaunch: boolean;
  confirmDelete: boolean;
  showSplash: boolean;
  onboardingDone: boolean;
}

export const DEFAULT_SETTINGS: Settings = {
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
  onboardingDone: false,
};

export interface JavaInstall {
  path: string;
  major: number;
  version: string;
  arch: string | null;
  vendor: string | null;
  source: string;
  managed: boolean;
}

export interface VersionSummary {
  id: string;
  type: string; // "release" | "snapshot" | "old_beta" | "old_alpha"
  url: string;
  time?: string | null;
  releaseTime?: string | null;
  sha1?: string | null;
  complianceLevel?: number | null;
}

export interface LoaderVersionInfo {
  version: string;
  stable: boolean;
}

export interface ProgressUpdate {
  taskId: string;
  label: string;
  stage: string; // prepare | download | verify | extract | install | done
  bytesDone: number;
  bytesTotal: number;
  filesDone: number;
  filesTotal: number;
  currentFile: string | null;
  bytesPerSec: number;
  etaSecs: number | null;
  fraction: number;
  done: boolean;
  message: string | null;
}

export type TaskStatus = 'running' | 'done' | 'failed' | 'cancelled';

export interface TaskInfo {
  id: string;
  kind: string; // install | launch | mod | modpack | import | export
  label: string;
  instanceId: string | null;
  status: TaskStatus;
  error: string | null;
  pid: number | null;
  createdAt: number;
  finishedAt: number | null;
}

export type ConsoleStream = 'stdout' | 'stderr' | 'system';
export interface ConsoleEvent {
  instanceId: string;
  stream: ConsoleStream;
  line: string;
  timestampMs: number;
}

export interface CrashAnalysis {
  matched: string;
  title: string;
  explanation: string;
  suggestions: string[];
  logExcerpt: string[];
}

export interface GameExit {
  instanceId: string;
  exitCode: number | null;
  crashed: boolean;
  analysis: CrashAnalysis | null;
  crashReportPath: string | null;
  latestLogPath: string | null;
  ranSecs: number;
}

export interface DeviceCodeInfo {
  deviceCode: string;
  userCode: string;
  verificationUri: string;
  expiresIn: number;
  interval: number;
  message: string;
}

export type DeviceLoginStatus =
  | { status: 'pending' }
  | { status: 'slowDown' }
  | { status: 'complete'; account: Account };

export interface InstalledMod {
  filename: string;
  projectId: string | null;
  versionId: string | null;
  name: string;
  versionNumber: string | null;
  sha1: string | null;
  enabled: boolean;
  source: string; // "modrinth" | "manual"
  installedAt: string;
}

export interface ModInstallResult {
  installed: InstalledMod[];
  alreadyPresent: string[];
}

export interface ModUpdate {
  filename: string;
  projectId: string;
  name: string;
  currentVersionId: string | null;
  latestVersionId: string;
  latestVersionNumber: string;
  latestFilename: string;
  changelog: string | null;
}

function snakeToCamel(key: string): string {
  return key.replace(/_([a-z0-9])/g, (_, c: string) => c.toUpperCase());
}

/** Convert API snake_case keys to camelCase for frontend use. */
export function camelize<T>(value: unknown): T {
  if (Array.isArray(value)) return value.map((v) => camelize(v)) as unknown as T;
  if (value && typeof value === 'object') {
    const out: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
      out[snakeToCamel(k)] = camelize(v);
    }
    return out as T;
  }
  return value as T;
}

// ---- Modrinth (camelCased by the API wrappers) ----

export interface SearchHit {
  projectId: string;
  projectType: string;
  slug: string;
  author: string;
  organization: string | null;
  title: string;
  description: string;
  categories: string[];
  displayCategories: string[];
  versions: string[];
  downloads: number;
  follows: number;
  iconUrl: string | null;
  dateCreated: string | null;
  dateModified: string | null;
  latestVersion: string | null;
  license: unknown;
  gallery: unknown[];
  color: number | null;
  clientSide: string | null;
  serverSide: string | null;
}

export interface SearchResponse {
  hits: SearchHit[];
  offset: number;
  limit: number;
  totalHits: number;
}

export interface GalleryImage {
  url: string;
  featured: boolean;
  title: string | null;
  description: string | null;
}

export interface License {
  id: string;
  name: string;
  url: string | null;
}

export interface ModrinthProject {
  id: string;
  slug: string;
  projectType: string;
  title: string;
  description: string;
  body: string;
  published: string | null;
  updated: string | null;
  license: License | null;
  downloads: number;
  followers: number;
  categories: string[];
  additionalCategories: string[];
  gameVersions: string[];
  loaders: string[];
  versions: string[];
  iconUrl: string | null;
  issuesUrl: string | null;
  sourceUrl: string | null;
  wikiUrl: string | null;
  discordUrl: string | null;
  gallery: GalleryImage[];
  color: number | null;
  clientSide: string | null;
  serverSide: string | null;
}

export interface VersionHashes {
  sha1: string;
  sha512: string;
}

export interface VersionFile {
  url: string;
  filename: string;
  primary: boolean;
  size: number;
  hashes: VersionHashes;
  fileType: string | null;
}

export interface Dependency {
  versionId: string | null;
  projectId: string | null;
  fileName: string | null;
  dependencyType: string;
}

export interface ModrinthVersion {
  id: string;
  projectId: string;
  name: string;
  versionNumber: string;
  changelog: string | null;
  datePublished: string | null;
  downloads: number;
  versionType: string;
  gameVersions: string[];
  loaders: string[];
  files: VersionFile[];
  dependencies: Dependency[];
  featured: boolean;
  status: string | null;
}

export interface SearchRequest {
  query: string;
  projectType: string;
  gameVersion?: string | null;
  loader?: string | null;
  category?: string | null;
  index: string;
  offset: number;
  limit: number;
}

export interface ExportOptions {
  worlds: boolean;
  mods: boolean;
  config: boolean;
  resourcePacks: boolean;
  screenshots: boolean;
}

export interface ExportSummary {
  path: string;
  files: number;
  bytes: number;
}

export interface LogEntry {
  name: string;
  kind: 'log' | 'crash' | string;
  size: number;
  modifiedMs: number | null;
}

export interface DirEntryInfo {
  name: string;
  path: string;
  isDir: boolean;
  size: number;
  modifiedMs: number | null;
}

export interface PathsInfo {
  dataDir: string;
  configDir: string;
  cacheDir: string;
  portable: boolean;
  dbPath: string;
}

export type EditionState = 'ready' | 'needs-setup' | 'not-installed' | 'coming-soon';

export interface EditionInfo {
  id: string;
  displayName: string;
  experimental: boolean;
  available: boolean;
  implemented: boolean;
  state: EditionState;
  detail: string | null;
  version: string | null;
  mcVersion: string | null;
  gamePath: string | null;
  resourcesPath: string | null;
  gameHome: string | null;
}

export interface BootstrapInfo {
  displayName: string;
  version: string;
  disclaimer: string;
  settings: Settings;
  accounts: Account[];
  offlineUnlocked: boolean;
  devOfflineUnlock: boolean;
  offlineVerifiedAt: string | null;
  msConfigured: boolean;
  instances: Instance[];
  paths: PathsInfo;
  java: JavaInstall[];
  editions: EditionInfo[];
  offlineWarnings: string[];
  themes: string[];
  animationLevels: string[];
  jvmPresets: string[];
}

export interface LaunchOptions {
  quickPlay?: string | null;
  demo?: boolean;
  ignoreResolution?: boolean;
}
