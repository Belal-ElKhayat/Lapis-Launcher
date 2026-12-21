import { call } from './ipc';
import type {
  CreateInstanceRequest,
  DirEntryInfo,
  ExportOptions,
  ExportSummary,
  Instance,
  InstalledMod,
  LaunchOptions,
  LogEntry,
  ModInstallResult,
  ModUpdate,
} from './types';

export const listInstances = () => call<Instance[]>('list_instances');
export const getInstance = (id: string) => call<Instance>('get_instance', { id });
export const createInstance = (request: CreateInstanceRequest) =>
  call<Instance>('create_instance', { request });
export const updateInstance = (instance: Instance) => call<Instance>('update_instance', { instance });
export const deleteInstance = (id: string) => call<void>('delete_instance', { id });
export const duplicateInstance = (id: string, name?: string) =>
  call<Instance>('duplicate_instance', { id, name: name ?? null });
export const reorderInstances = (orderedIds: string[]) =>
  call<void>('reorder_instances', { orderedIds });

export const exportInstance = (instanceId: string, dest: string, options?: ExportOptions) =>
  call<ExportSummary>('export_instance', { instanceId, dest, options: options ?? null });
export const importArchive = (path: string) => call<Instance>('import_archive', { path });
export const importPrismFolder = (path: string) => call<Instance>('import_prism_folder', { path });

export const installInstance = (instanceId: string) =>
  call<string>('install_instance', { instanceId });
export const launchInstance = (instanceId: string, accountId: string, options?: LaunchOptions) =>
  call<string>('launch_instance', { instanceId, accountId, options: options ?? null });
export const killGame = (instanceId: string) => call<void>('kill_game', { instanceId });
export const cancelTask = (taskId: string) => call<void>('cancel_task', { taskId });

export const listMods = (instanceId: string) => call<InstalledMod[]>('list_mods', { instanceId });
export const setModEnabled = (instanceId: string, filename: string, enabled: boolean) =>
  call<InstalledMod>('set_mod_enabled', { instanceId, filename, enabled });
export const removeMod = (instanceId: string, filename: string) =>
  call<void>('remove_mod', { instanceId, filename });
export const installMod = (instanceId: string, projectId: string, versionId?: string) =>
  call<ModInstallResult>('install_mod', {
    instanceId,
    projectId,
    versionId: versionId ?? null,
  });
export const installModpack = (projectId: string, versionId?: string) =>
  call<Instance>('install_modpack', { projectId, versionId: versionId ?? null });
export const installExtraFile = (
  instanceId: string,
  projectId: string,
  folder: 'resourcepacks' | 'shaderpacks',
  projectTitle?: string,
  versionId?: string
) =>
  call<InstalledMod>('install_extra_file', {
    instanceId,
    projectId,
    projectTitle: projectTitle ?? null,
    versionId: versionId ?? null,
    folder,
  });
export const checkModUpdates = (instanceId: string) =>
  call<ModUpdate[]>('check_mod_updates', { instanceId });

export const listInstanceLogs = (instanceId: string) =>
  call<LogEntry[]>('list_instance_logs', { instanceId });
export const readInstanceLog = (instanceId: string, name: string) =>
  call<string>('read_instance_log', { instanceId, name });
export const listInstanceFiles = (instanceId: string, folder: string) =>
  call<DirEntryInfo[]>('list_instance_files', { instanceId, folder });

export const openInstanceFolder = (instanceId: string) =>
  call<void>('open_instance_folder', { instanceId });
export const openDataFile = (path: string) => call<void>('open_data_file', { path });
export const openExternal = (url: string) => call<void>('open_external', { url });
