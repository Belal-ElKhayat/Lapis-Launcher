//! Tauri commands: a thin layer over `launcher-core`.
//!
//! Long-running work (install, launch, mod installs) runs on background
//! tasks and reports through events (`lapis://progress`, `lapis://console`,
//! `lapis://task`, `lapis://game-exit`). Commands only validate inputs,
//! forward to [`Launcher`] and translate results.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use launcher_core::accounts::offline::OFFLINE_WARNINGS;
use launcher_core::accounts::{Account, DeviceCodeInfo, DeviceLoginStatus};
use launcher_core::archive::list_zip;
use launcher_core::error::LauncherError;
use launcher_core::events::ProgressSink;
use launcher_core::instances::import_export::{ExportOptions, ExportSummary};
use launcher_core::instances::model::Instance;
use launcher_core::java::detect::JavaInstall;
use launcher_core::loaders::LoaderVersionInfo;
use launcher_core::modrinth::client::SearchQuery;
use launcher_core::modrinth::install::{InstalledMod, ModInstallResult, ModUpdate};
use launcher_core::modrinth::models::{Project, SearchResponse, Version};
use launcher_core::service::{CreateInstanceRequest, LaunchOptions};
use launcher_core::settings::{self, Settings};
use launcher_core::time::now_unix;
use launcher_core::versions::manifest::VersionSummary;
use launcher_core::Launcher;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tokio_util::sync::CancellationToken;

use crate::events::{console_sink, emit_data_changed, emit_game_exit, emit_task, progress_sink};
use crate::state::{kill_pid, AppState, TaskInfo};

type CmdResult<T> = Result<T, LauncherError>;

static TASK_COUNTER: AtomicU64 = AtomicU64::new(1);

fn new_task_id(kind: &str) -> String {
    let n = TASK_COUNTER.fetch_add(1, Ordering::Relaxed);
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{kind}-{ms:x}-{n}")
}

// ---------------------------------------------------------------------------
// Bootstrap and settings
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsInfo {
    pub data_dir: String,
    pub config_dir: String,
    pub cache_dir: String,
    pub portable: bool,
    pub db_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditionInfo {
    pub id: String,
    pub display_name: String,
    pub experimental: bool,
    pub available: bool,
    pub implemented: bool,
    /// "ready" | "needs-setup" | "not-installed" | "coming-soon"
    pub state: String,
    pub detail: Option<String>,
    pub version: Option<String>,
    pub mc_version: Option<String>,
    pub game_path: Option<String>,
    pub resources_path: Option<String>,
    pub game_home: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapInfo {
    pub display_name: String,
    pub version: String,
    pub disclaimer: String,
    pub settings: Settings,
    pub accounts: Vec<Account>,
    pub offline_unlocked: bool,
    pub dev_offline_unlock: bool,
    pub offline_verified_at: Option<String>,
    pub ms_configured: bool,
    pub instances: Vec<Instance>,
    pub paths: PathsInfo,
    pub java: Vec<JavaInstall>,
    pub editions: Vec<EditionInfo>,
    pub offline_warnings: Vec<String>,
    pub themes: Vec<String>,
    pub animation_levels: Vec<String>,
    pub jvm_presets: Vec<String>,
}

fn paths_info(launcher: &Launcher) -> PathsInfo {
    PathsInfo {
        data_dir: launcher.paths.data_dir.to_string_lossy().to_string(),
        config_dir: launcher.paths.config_dir.to_string_lossy().to_string(),
        cache_dir: launcher.paths.cache_dir.to_string_lossy().to_string(),
        portable: launcher.paths.portable,
        db_path: launcher.paths.db_path().to_string_lossy().to_string(),
    }
}

fn edition_catalog_info(launcher: &Launcher) -> Vec<EditionInfo> {
    launcher
        .edition_catalog()
        .into_iter()
        .map(|e| EditionInfo {
            id: e.id,
            display_name: e.display_name,
            experimental: e.experimental,
            available: e.available,
            implemented: e.implemented,
            state: e.state,
            detail: e.detail,
            version: e.version,
            mc_version: e.mc_version,
            game_path: e.game_path,
            resources_path: e.resources_path,
            game_home: e.game_home,
        })
        .collect()
}

/// Re-scan installed editions (used by the wizard's "Recheck" action).
#[tauri::command]
pub async fn list_editions(state: State<'_, AppState>) -> CmdResult<Vec<EditionInfo>> {
    let launcher = state.launcher()?;
    Ok(edition_catalog_info(&launcher))
}

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> CmdResult<BootstrapInfo> {
    let launcher = state.launcher()?;
    let settings = launcher.settings()?;
    let accounts = launcher.accounts.list()?;
    let offline_unlocked = launcher.accounts.offline_unlocked()?;
    let offline_verified_at = launcher.accounts.owner_verified_at()?;
    let instances = launcher.instances.list()?;
    let java = launcher.detected_java();
    let editions = edition_catalog_info(&launcher);
    let info = BootstrapInfo {
        display_name: launcher_core::brand::APP_DISPLAY_NAME.to_string(),
        version: launcher_core::brand::APP_VERSION.to_string(),
        disclaimer: launcher_core::brand::DISCLAIMER.to_string(),
        settings,
        accounts,
        offline_unlocked,
        dev_offline_unlock: launcher_core::accounts::offline::dev_offline_unlock(),
        offline_verified_at,
        ms_configured: launcher.ms_client_configured(),
        instances,
        paths: paths_info(&launcher),
        java,
        editions,
        offline_warnings: OFFLINE_WARNINGS.iter().map(|s| s.to_string()).collect(),
        themes: settings::THEMES.iter().map(|s| s.to_string()).collect(),
        animation_levels: settings::ANIMATION_LEVELS
            .iter()
            .map(|s| s.to_string())
            .collect(),
        jvm_presets: settings::JVM_PRESETS
            .iter()
            .map(|s| s.to_string())
            .collect(),
    };
    Ok(info)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> CmdResult<Settings> {
    state.launcher()?.settings()
}

#[tauri::command]
pub async fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: Settings,
) -> CmdResult<Settings> {
    let updated = state.launcher()?.update_settings(settings)?;
    emit_data_changed(&app, "settings");
    Ok(updated)
}

#[tauri::command]
pub async fn detect_java(state: State<'_, AppState>) -> CmdResult<Vec<JavaInstall>> {
    Ok(state.launcher()?.detected_java())
}

// ---------------------------------------------------------------------------
// Versions and loaders
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_versions(
    state: State<'_, AppState>,
    include_snapshots: bool,
    refresh: bool,
) -> CmdResult<Vec<VersionSummary>> {
    state
        .launcher()?
        .list_versions(include_snapshots, refresh)
        .await
}

#[tauri::command]
pub async fn list_loader_versions(
    state: State<'_, AppState>,
    loader: String,
    mc_version: String,
) -> CmdResult<Vec<LoaderVersionInfo>> {
    let launcher = state.launcher()?;
    let kind = launcher_core::instances::model::LoaderKind::parse(&loader)
        .ok_or_else(|| LauncherError::InvalidInput(format!("unknown mod loader: {loader}")))?;
    launcher.loader_versions(kind, &mc_version).await
}

// ---------------------------------------------------------------------------
// Accounts
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountsOverview {
    pub accounts: Vec<Account>,
    pub offline_unlocked: bool,
    pub dev_offline_unlock: bool,
    pub offline_verified_at: Option<String>,
}

#[tauri::command]
pub async fn accounts_overview(state: State<'_, AppState>) -> CmdResult<AccountsOverview> {
    let launcher = state.launcher()?;
    Ok(AccountsOverview {
        accounts: launcher.accounts.list()?,
        offline_unlocked: launcher.accounts.offline_unlocked()?,
        dev_offline_unlock: launcher_core::accounts::offline::dev_offline_unlock(),
        offline_verified_at: launcher.accounts.owner_verified_at()?,
    })
}

#[tauri::command]
pub async fn ms_login_start(state: State<'_, AppState>) -> CmdResult<DeviceCodeInfo> {
    state.launcher()?.accounts.start_device_login().await
}

#[tauri::command]
pub async fn ms_login_poll(
    app: AppHandle,
    state: State<'_, AppState>,
    device_code: String,
) -> CmdResult<DeviceLoginStatus> {
    let status = state
        .launcher()?
        .accounts
        .poll_device_login(&device_code)
        .await?;
    if matches!(status, DeviceLoginStatus::Complete { .. }) {
        emit_data_changed(&app, "accounts");
    }
    Ok(status)
}

#[tauri::command]
pub async fn add_offline_account(
    app: AppHandle,
    state: State<'_, AppState>,
    username: String,
) -> CmdResult<Account> {
    let account = state
        .launcher()?
        .accounts
        .add_offline_account(&username)
        .await?;
    emit_data_changed(&app, "accounts");
    Ok(account)
}

#[tauri::command]
pub async fn rename_offline_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    username: String,
) -> CmdResult<Account> {
    let account = state
        .launcher()?
        .accounts
        .rename_offline_account(&id, &username)
        .await?;
    emit_data_changed(&app, "accounts");
    Ok(account)
}

#[tauri::command]
pub async fn set_offline_skin(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    skin_path: Option<String>,
) -> CmdResult<Account> {
    let account = state
        .launcher()?
        .accounts
        .set_offline_skin(&id, skin_path.as_deref())?;
    emit_data_changed(&app, "accounts");
    Ok(account)
}

#[tauri::command]
pub async fn refresh_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CmdResult<Account> {
    let launcher = state.launcher()?;
    let account = launcher
        .accounts
        .store
        .get(&id)?
        .ok_or_else(|| LauncherError::NotFound("account".into()))?;
    let updated = launcher.accounts.refresh(&account).await?;
    emit_data_changed(&app, "accounts");
    Ok(updated)
}

#[tauri::command]
pub async fn remove_account(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CmdResult<()> {
    state.launcher()?.accounts.remove(&id).await?;
    emit_data_changed(&app, "accounts");
    Ok(())
}

// ---------------------------------------------------------------------------
// Instances
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_instances(state: State<'_, AppState>) -> CmdResult<Vec<Instance>> {
    state.launcher()?.instances.list()
}

#[tauri::command]
pub async fn get_instance(state: State<'_, AppState>, id: String) -> CmdResult<Instance> {
    state.launcher()?.instances.get(&id)
}

#[tauri::command]
pub async fn create_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    request: CreateInstanceRequest,
) -> CmdResult<Instance> {
    let instance = state.launcher()?.create_instance(request)?;
    emit_data_changed(&app, "instances");
    Ok(instance)
}

#[tauri::command]
pub async fn update_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance: Instance,
) -> CmdResult<Instance> {
    let launcher = state.launcher()?;
    // Keep the resolved version id unless the user changed the version/loader
    // in a way that invalidates it.
    let existing = launcher.instances.get(&instance.id)?;
    let mut instance = instance;
    let loader_version_changed = instance
        .loader_version
        .as_deref()
        .is_some_and(|v| existing.loader_version.as_deref() != Some(v));
    if existing.mc_version != instance.mc_version
        || existing.loader != instance.loader
        || loader_version_changed
    {
        instance.resolved_version_id = None;
    }
    launcher.instances.save(&instance)?;
    emit_data_changed(&app, "instances");
    launcher.instances.get(&instance.id)
}

#[tauri::command]
pub async fn delete_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> CmdResult<()> {
    state.launcher()?.instances.delete(&id)?;
    emit_data_changed(&app, "instances");
    Ok(())
}

#[tauri::command]
pub async fn duplicate_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: Option<String>,
) -> CmdResult<Instance> {
    let copy = state
        .launcher()?
        .instances
        .duplicate(&id, name.as_deref())?;
    emit_data_changed(&app, "instances");
    Ok(copy)
}

#[tauri::command]
pub async fn reorder_instances(
    state: State<'_, AppState>,
    ordered_ids: Vec<String>,
) -> CmdResult<()> {
    state.launcher()?.instances.reorder(&ordered_ids)
}

#[tauri::command]
pub async fn export_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    dest: String,
    options: Option<ExportOptions>,
) -> CmdResult<ExportSummary> {
    let launcher = state.launcher()?;
    let task_id = new_task_id("export");
    let token = CancellationToken::new();
    let label = format!(
        "Exporting {}",
        launcher
            .instances
            .get(&instance_id)
            .map(|i| i.name)
            .unwrap_or_default()
    );
    let info = TaskInfo {
        id: task_id.clone(),
        kind: "export".into(),
        label,
        instance_id: Some(instance_id.clone()),
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token);
    emit_task(&app, &info);
    let opts = options.unwrap_or_default();
    let result: CmdResult<ExportSummary> = tauri::async_runtime::spawn_blocking(move || {
        launcher.export_instance(&instance_id, Path::new(&dest), &opts)
    })
    .await
    .map_err(|e| LauncherError::Other(format!("export task failed: {e}")))?;
    match &result {
        Ok(summary) => {
            if let Some(i) = state.tasks.finish(&task_id, "done", None) {
                emit_task(&app, &i);
            }
            let _ = summary;
        }
        Err(e) => {
            if let Some(i) = state.tasks.finish(&task_id, "failed", Some(e.to_string())) {
                emit_task(&app, &i);
            }
        }
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArchiveKind {
    LapisExport,
    Modpack,
}

fn detect_archive_kind(path: &Path) -> CmdResult<ArchiveKind> {
    let names = list_zip(path)?;
    if names.iter().any(|n| n == "lapis-export.json") {
        return Ok(ArchiveKind::LapisExport);
    }
    if names.iter().any(|n| n == "modrinth.index.json") {
        return Ok(ArchiveKind::Modpack);
    }
    Err(LauncherError::InvalidInput(
        "Unsupported archive. Choose a Lapis instance export (.zip) or a Modrinth modpack (.mrpack).".into(),
    ))
}

#[tauri::command]
pub async fn import_archive(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> CmdResult<Instance> {
    let launcher = state.launcher()?;
    let archive = PathBuf::from(&path);
    let kind = detect_archive_kind(&archive)?;
    let task_id = new_task_id("import");
    let token = CancellationToken::new();
    let kind_name = match kind {
        ArchiveKind::LapisExport => "instance",
        ArchiveKind::Modpack => "modpack",
    };
    let info = TaskInfo {
        id: task_id.clone(),
        kind: kind_name.into(),
        label: match kind {
            ArchiveKind::LapisExport => "Importing instance".to_string(),
            ArchiveKind::Modpack => "Installing modpack".to_string(),
        },
        instance_id: None,
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token.clone());
    emit_task(&app, &info);

    let result: CmdResult<Instance> = match kind {
        ArchiveKind::LapisExport => {
            tauri::async_runtime::spawn_blocking(move || launcher.import_lapis_export(&archive))
                .await
                .map_err(|e| LauncherError::Other(format!("import task failed: {e}")))?
        }
        ArchiveKind::Modpack => {
            launcher
                .import_modpack(&archive, progress_sink(&app), &task_id, token.clone())
                .await
        }
    };
    match &result {
        Ok(inst) => {
            if let Some(mut i) = state.tasks.finish(&task_id, "done", None) {
                i.instance_id = Some(inst.id.clone());
                emit_task(&app, &i);
            }
            emit_data_changed(&app, "instances");
        }
        Err(e) => {
            let status = if matches!(e, LauncherError::Cancelled) {
                "cancelled"
            } else {
                "failed"
            };
            if let Some(i) = state.tasks.finish(&task_id, status, Some(e.to_string())) {
                emit_task(&app, &i);
            }
        }
    }
    result
}

#[tauri::command]
pub async fn import_prism_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> CmdResult<Instance> {
    let launcher = state.launcher()?;
    let dir = PathBuf::from(path);
    let instance =
        tauri::async_runtime::spawn_blocking(move || launcher.import_prism_instance(&dir))
            .await
            .map_err(|e| LauncherError::Other(format!("import task failed: {e}")))??;
    emit_data_changed(&app, "instances");
    Ok(instance)
}

// ---------------------------------------------------------------------------
// Install and launch (background tasks)
// ---------------------------------------------------------------------------

fn finish_task(app: &AppHandle, state: &AppState, task_id: &str, result: &CmdResult<()>) {
    match result {
        Ok(()) => {
            if let Some(info) = state.tasks.finish(task_id, "done", None) {
                emit_task(app, &info);
            }
        }
        Err(e) => {
            let status = if matches!(e, LauncherError::Cancelled) {
                "cancelled"
            } else {
                "failed"
            };
            if let Some(info) = state.tasks.finish(task_id, status, Some(e.to_string())) {
                emit_task(app, &info);
            }
        }
    }
}

#[tauri::command]
pub async fn install_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<String> {
    let launcher = state.launcher()?;
    let instance = launcher.instances.get(&instance_id)?;
    let task_id = new_task_id("install");
    let token = CancellationToken::new();
    let info = TaskInfo {
        id: task_id.clone(),
        kind: "install".into(),
        label: format!("Installing {}", instance.name),
        instance_id: Some(instance_id.clone()),
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token.clone());
    emit_task(&app, &info);

    let app2 = app.clone();
    let task_id2 = task_id.clone();
    tauri::async_runtime::spawn(async move {
        let state = app2.state::<AppState>();
        let result: CmdResult<()> = async {
            let launcher = state.launcher()?;
            launcher
                .install_instance(&instance_id, progress_sink(&app2), &task_id2, token)
                .await?;
            Ok(())
        }
        .await;
        finish_task(&app2, &state, &task_id2, &result);
        emit_data_changed(&app2, "instances");
    });
    Ok(task_id)
}

#[tauri::command]
pub async fn launch_instance(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    account_id: String,
    options: Option<LaunchOptions>,
) -> CmdResult<String> {
    let launcher = state.launcher()?;
    let instance = launcher.instances.get(&instance_id)?;
    let is_bedrock = instance.edition == "bedrock";
    // Refuse to start a second copy of the same instance.
    if state.games.lock().unwrap().contains_key(&instance_id) {
        return Err(LauncherError::InvalidInput(format!(
            "{} is already running.",
            instance.name
        )));
    }
    let task_id = new_task_id("launch");
    let token = CancellationToken::new();
    let info = TaskInfo {
        id: task_id.clone(),
        kind: "launch".into(),
        label: format!("Launching {}", instance.name),
        instance_id: Some(instance_id.clone()),
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token.clone());
    emit_task(&app, &info);

    let app2 = app.clone();
    let task_id2 = task_id.clone();
    let options = options.unwrap_or_default();
    tauri::async_runtime::spawn(async move {
        let state = app2.state::<AppState>();
        let result: CmdResult<()> = async {
            let launcher = state.launcher()?;
            let hide_on_launch = launcher
                .settings()
                .map(|s| s.hide_on_launch)
                .unwrap_or(false);
            let console = console_sink(&app2, &instance_id);
            let progress: ProgressSink = progress_sink(&app2);
            let game = launcher
                .launch_instance(
                    &instance_id,
                    &account_id,
                    options,
                    console,
                    progress,
                    &task_id2,
                    token,
                )
                .await?;
            let pid = game.process.id();
            // Bedrock is a Store app: never register it as killable. The user
            // closes the game itself so a world cannot be lost.
            if !is_bedrock {
                state.tasks.set_pid(&task_id2, pid);
                if let Some(pid) = pid {
                    state.games.lock().unwrap().insert(instance_id.clone(), pid);
                }
            }
            if let Some(info) = state.tasks.snapshot(&task_id2) {
                emit_task(&app2, &info);
            }
            // The launch task is complete once the game is running; exit is
            // reported separately so the UI can show the "running" state.
            if let Some(info) = state.tasks.finish(&task_id2, "done", None) {
                emit_task(&app2, &info);
            }
            emit_data_changed(&app2, "instances");
            // "Hide the launcher while playing": minimise once the game is
            // actually running, and restore the window when it exits.
            if hide_on_launch {
                if let Some(win) = app2.get_webview_window("main") {
                    let _ = win.minimize();
                }
            }
            let exit = launcher.wait_for_game(game).await;
            if hide_on_launch {
                if let Some(win) = app2.get_webview_window("main") {
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
            state.games.lock().unwrap().remove(&instance_id);
            emit_game_exit(&app2, &exit);
            emit_data_changed(&app2, "instances");
            Ok(())
        }
        .await;
        // If launching failed, the task may still be registered.
        if let Some(info) = state.tasks.snapshot(&task_id2) {
            let status = match &result {
                Err(LauncherError::Cancelled) => "cancelled",
                _ => "failed",
            };
            let err = result.err().map(|e| e.to_string());
            let _ = info;
            if let Some(info) = state.tasks.finish(&task_id2, status, err) {
                emit_task(&app2, &info);
            }
            emit_data_changed(&app2, "instances");
        }
    });
    Ok(task_id)
}

#[tauri::command]
pub async fn cancel_task(state: State<'_, AppState>, task_id: String) -> CmdResult<()> {
    if let Some(pid) = state.tasks.cancel(&task_id) {
        kill_pid(pid);
    }
    Ok(())
}

#[tauri::command]
pub async fn kill_game(state: State<'_, AppState>, instance_id: String) -> CmdResult<()> {
    let launcher = state.launcher()?;
    if launcher.instances.get(&instance_id)?.edition == "bedrock" {
        return Err(LauncherError::InvalidInput(
            "Close Minecraft: Bedrock Edition from the game window.".into(),
        ));
    }
    let pid = state.games.lock().unwrap().get(&instance_id).copied();
    if let Some(pid) = pid {
        kill_pid(pid);
    }
    Ok(())
}

#[tauri::command]
pub async fn list_tasks(state: State<'_, AppState>) -> CmdResult<Vec<TaskInfo>> {
    Ok(state.tasks.list())
}

// ---------------------------------------------------------------------------
// Mods
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn list_mods(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<Vec<InstalledMod>> {
    state.launcher()?.list_mods(&instance_id)
}

#[tauri::command]
pub async fn set_mod_enabled(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    filename: String,
    enabled: bool,
) -> CmdResult<InstalledMod> {
    let updated = state
        .launcher()?
        .set_mod_enabled(&instance_id, &filename, enabled)?;
    emit_data_changed(&app, "mods");
    Ok(updated)
}

#[tauri::command]
pub async fn remove_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    filename: String,
) -> CmdResult<()> {
    state.launcher()?.remove_mod(&instance_id, &filename)?;
    emit_data_changed(&app, "mods");
    Ok(())
}

#[tauri::command]
pub async fn install_mod(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    project_id: String,
    version_id: Option<String>,
) -> CmdResult<ModInstallResult> {
    let launcher = state.launcher()?;
    let task_id = new_task_id("mod");
    let token = CancellationToken::new();
    let info = TaskInfo {
        id: task_id.clone(),
        kind: "mod".into(),
        label: "Installing mod".into(),
        instance_id: Some(instance_id.clone()),
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token.clone());
    emit_task(&app, &info);
    let result = launcher
        .install_mod(
            &instance_id,
            &project_id,
            version_id,
            progress_sink(&app),
            &task_id,
            token,
        )
        .await;
    match &result {
        Ok(_) => {
            if let Some(i) = state.tasks.finish(&task_id, "done", None) {
                emit_task(&app, &i);
            }
            emit_data_changed(&app, "mods");
        }
        Err(e) => {
            let status = if matches!(e, LauncherError::Cancelled) {
                "cancelled"
            } else {
                "failed"
            };
            if let Some(i) = state.tasks.finish(&task_id, status, Some(e.to_string())) {
                emit_task(&app, &i);
            }
        }
    }
    result
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirEntryInfo {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_ms: Option<u64>,
}

/// List top-level entries of a known sub-folder of an instance's game dir.
#[tauri::command]
pub async fn list_instance_files(
    state: State<'_, AppState>,
    instance_id: String,
    folder: String,
) -> CmdResult<Vec<DirEntryInfo>> {
    if !matches!(
        folder.as_str(),
        "resourcepacks" | "saves" | "screenshots" | "shaderpacks"
    ) {
        return Err(LauncherError::InvalidInput(format!(
            "folder not allowed: {folder}"
        )));
    }
    let launcher = state.launcher()?;
    let instance = launcher.instances.get(&instance_id)?;
    let dir = launcher.effective_game_dir(&instance).join(&folder);
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            out.push(DirEntryInfo {
                name: entry.file_name().to_string_lossy().to_string(),
                path: path.to_string_lossy().to_string(),
                is_dir: meta.is_dir(),
                size: if meta.is_dir() { 0 } else { meta.len() },
                modified_ms: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64),
            });
        }
    }
    out.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(out)
}

#[tauri::command]
pub async fn install_modpack(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    version_id: Option<String>,
) -> CmdResult<Instance> {
    let launcher = state.launcher()?;
    let task_id = new_task_id("modpack");
    let token = CancellationToken::new();
    let info = TaskInfo {
        id: task_id.clone(),
        kind: "modpack".into(),
        label: "Installing modpack".into(),
        instance_id: None,
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token.clone());
    emit_task(&app, &info);
    let result = launcher
        .install_modpack_project(
            &project_id,
            version_id,
            progress_sink(&app),
            &task_id,
            token,
        )
        .await;
    match &result {
        Ok(inst) => {
            if let Some(mut i) = state.tasks.finish(&task_id, "done", None) {
                i.instance_id = Some(inst.id.clone());
                emit_task(&app, &i);
            }
            emit_data_changed(&app, "instances");
        }
        Err(e) => {
            let status = if matches!(e, LauncherError::Cancelled) {
                "cancelled"
            } else {
                "failed"
            };
            if let Some(i) = state.tasks.finish(&task_id, status, Some(e.to_string())) {
                emit_task(&app, &i);
            }
        }
    }
    result
}

/// Install a resource pack or shader pack zip from Modrinth.
#[tauri::command]
pub async fn install_extra_file(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    project_id: String,
    project_title: Option<String>,
    version_id: Option<String>,
    folder: String,
) -> CmdResult<InstalledMod> {
    let launcher = state.launcher()?;
    let task_id = new_task_id("mod");
    let token = CancellationToken::new();
    let info = TaskInfo {
        id: task_id.clone(),
        kind: "mod".into(),
        label: format!(
            "Installing {}",
            project_title.unwrap_or_else(|| "pack".into())
        ),
        instance_id: Some(instance_id.clone()),
        status: "running".into(),
        error: None,
        pid: None,
        created_at: now_unix(),
        finished_at: None,
    };
    state.tasks.register(info.clone(), token.clone());
    emit_task(&app, &info);
    let result = launcher
        .install_extra_file(
            &instance_id,
            &project_id,
            version_id,
            &folder,
            progress_sink(&app),
            &task_id,
            token,
        )
        .await;
    match &result {
        Ok(_) => {
            if let Some(i) = state.tasks.finish(&task_id, "done", None) {
                emit_task(&app, &i);
            }
            emit_data_changed(&app, "files");
        }
        Err(e) => {
            let status = if matches!(e, LauncherError::Cancelled) {
                "cancelled"
            } else {
                "failed"
            };
            if let Some(i) = state.tasks.finish(&task_id, status, Some(e.to_string())) {
                emit_task(&app, &i);
            }
        }
    }
    result
}

#[tauri::command]
pub async fn check_mod_updates(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<Vec<ModUpdate>> {
    state.launcher()?.check_mod_updates(&instance_id).await
}

// ---------------------------------------------------------------------------
// Modrinth
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchRequest {
    pub query: String,
    pub project_type: String,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub category: Option<String>,
    pub index: String,
    pub offset: u32,
    pub limit: u32,
}

impl Default for SearchRequest {
    fn default() -> Self {
        Self {
            query: String::new(),
            project_type: "mod".into(),
            game_version: None,
            loader: None,
            category: None,
            index: "relevance".into(),
            offset: 0,
            limit: 20,
        }
    }
}

#[tauri::command]
pub async fn modrinth_search(
    state: State<'_, AppState>,
    request: SearchRequest,
) -> CmdResult<SearchResponse> {
    let query = SearchQuery {
        query: request.query,
        project_type: request.project_type,
        game_version: request.game_version.filter(|s| !s.is_empty()),
        loader: request.loader.filter(|s| !s.is_empty()),
        category: request.category.filter(|s| !s.is_empty()),
        index: if request.index.is_empty() {
            "relevance".into()
        } else {
            request.index
        },
        offset: request.offset,
        limit: request.limit.clamp(1, 100),
    };
    state.launcher()?.search_modrinth(&query).await
}

#[tauri::command]
pub async fn modrinth_project(state: State<'_, AppState>, id: String) -> CmdResult<Project> {
    state.launcher()?.modrinth_project(&id).await
}

#[tauri::command]
pub async fn modrinth_versions(
    state: State<'_, AppState>,
    project_id: String,
    loader: Option<String>,
    game_version: Option<String>,
) -> CmdResult<Vec<Version>> {
    let loader_kind = match loader.as_deref() {
        Some(l) if !l.is_empty() => Some(
            launcher_core::instances::model::LoaderKind::parse(l)
                .ok_or_else(|| LauncherError::InvalidInput(format!("unknown mod loader: {l}")))?,
        ),
        _ => None,
    };
    state
        .launcher()?
        .modrinth_versions(
            &project_id,
            loader_kind,
            game_version.as_deref().filter(|v| !v.is_empty()),
        )
        .await
}

// ---------------------------------------------------------------------------
// Logs and files
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    /// Relative path inside the game directory, e.g. `logs/latest.log`.
    pub name: String,
    /// "log" or "crash"
    pub kind: String,
    pub size: u64,
    pub modified_ms: Option<u64>,
}

#[tauri::command]
pub async fn list_instance_logs(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<Vec<LogEntry>> {
    let launcher = state.launcher()?;
    let instance = launcher.instances.get(&instance_id)?;
    let game_dir = launcher.effective_game_dir(&instance);
    let mut out = Vec::new();
    for (dir, kind) in [("logs", "log"), ("crash-reports", "crash")] {
        let Ok(entries) = std::fs::read_dir(game_dir.join(dir)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(file_name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else {
                continue;
            };
            if file_name.ends_with(".gz") || file_name.ends_with(".lck") {
                continue;
            }
            let meta = entry.metadata().ok();
            out.push(LogEntry {
                name: format!("{dir}/{file_name}"),
                kind: kind.to_string(),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified_ms: meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64),
            });
        }
    }
    out.sort_by_key(|a| std::cmp::Reverse(a.modified_ms));
    Ok(out)
}

#[tauri::command]
pub async fn read_instance_log(
    state: State<'_, AppState>,
    instance_id: String,
    name: String,
) -> CmdResult<String> {
    let launcher = state.launcher()?;
    let instance = launcher.instances.get(&instance_id)?;
    let game_dir = launcher.effective_game_dir(&instance);
    if !(name.starts_with("logs/") || name.starts_with("crash-reports/"))
        || name.contains("..")
        || name.contains(':')
    {
        return Err(LauncherError::InvalidInput("invalid log path".into()));
    }
    let path = launcher_core::paths::safe_join(&game_dir, &name)?;
    let data = std::fs::read(&path).map_err(|_| LauncherError::NotFound(format!("log {name}")))?;
    // Show at most the last ~512 KiB of a large log.
    let slice = if data.len() > 512 * 1024 {
        let mut start = data.len() - 512 * 1024;
        while start < data.len() && (data[start] & 0b1100_0000) == 0b1000_0000 {
            start += 1;
        }
        &data[start..]
    } else {
        &data[..]
    };
    Ok(String::from_utf8_lossy(slice).to_string())
}

#[tauri::command]
pub async fn open_instance_folder(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<()> {
    let launcher = state.launcher()?;
    let instance = launcher.instances.get(&instance_id)?;
    let dir = launcher.effective_game_dir(&instance);
    std::fs::create_dir_all(&dir)?;
    open::that(&dir).map_err(|e| LauncherError::Other(format!("could not open folder: {e}")))
}

const EXTERNAL_ALLOWED_HOSTS: [&str; 7] = [
    "microsoft.com",
    "microsoftonline.com",
    "live.com",
    "minecraft.net",
    "modrinth.com",
    "github.com",
    "playhorizon.dev",
];

fn external_link_host(url: &str) -> CmdResult<&str> {
    let rest = url
        .strip_prefix("https://")
        .ok_or_else(|| LauncherError::InvalidInput("only https links can be opened".into()))?;
    Ok(rest.split(['/', ':', '?', '#']).next().unwrap_or(""))
}

fn external_host_allowed(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    EXTERNAL_ALLOWED_HOSTS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

/// Open an external documentation / sign-in page in the system browser.
/// Only a small allow-list of HTTPS hosts is accepted.
#[tauri::command]
pub async fn open_external(url: String) -> CmdResult<()> {
    let host = external_link_host(&url)?;
    if !external_host_allowed(host) {
        return Err(LauncherError::InvalidInput(format!(
            "links to {host} cannot be opened"
        )));
    }
    open::that(&url).map_err(|e| LauncherError::Other(format!("could not open link: {e}")))
}

/// Open a file inside the launcher data folder (crash reports, logs, ...).
#[tauri::command]
pub async fn open_data_file(state: State<'_, AppState>, path: String) -> CmdResult<()> {
    let launcher = state.launcher()?;
    let data_dir = std::fs::canonicalize(&launcher.paths.data_dir)?;
    let target = std::fs::canonicalize(&path)?;
    if !target.starts_with(&data_dir) {
        return Err(LauncherError::InvalidInput(
            "Only files inside the launcher data folder can be opened.".into(),
        ));
    }
    open::that(&target).map_err(|e| LauncherError::Other(format!("could not open file: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_links_allow_horizon_and_known_hosts() {
        for url in [
            "https://playhorizon.dev",
            "https://playhorizon.dev/docs",
            "https://www.playhorizon.dev/setup?x=1",
            "https://github.com/horizon-rust/horizon",
            "https://www.microsoft.com/link",
        ] {
            let host = external_link_host(url).expect("https url");
            assert!(external_host_allowed(host), "{url} should be allowed");
        }
    }

    #[test]
    fn external_links_reject_other_hosts_and_plain_http() {
        assert!(external_link_host("http://playhorizon.dev").is_err());
        for host in [
            "playhorizon.dev.evil.com",
            "notplayhorizon.dev",
            "example.com",
            "",
        ] {
            assert!(!external_host_allowed(host), "{host} should be rejected");
        }
    }
}
