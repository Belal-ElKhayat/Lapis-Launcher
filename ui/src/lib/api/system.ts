import { call } from './ipc';
import type {
  BootstrapInfo,
  EditionInfo,
  JavaInstall,
  LoaderVersionInfo,
  Settings,
  TaskInfo,
  VersionSummary,
} from './types';

export const bootstrap = () => call<BootstrapInfo>('bootstrap');
export const listEditions = () => call<EditionInfo[]>('list_editions');
export const getSettings = () => call<Settings>('get_settings');
export const updateSettings = (settings: Settings) => call<Settings>('update_settings', { settings });
export const detectJava = () => call<JavaInstall[]>('detect_java');

export const listVersions = (includeSnapshots: boolean, refresh = false) =>
  call<VersionSummary[]>('list_versions', { includeSnapshots, refresh });
export const listLoaderVersions = (loader: string, mcVersion: string) =>
  call<LoaderVersionInfo[]>('list_loader_versions', { loader, mcVersion });

export const listTasks = () => call<TaskInfo[]>('list_tasks');
