//! The `Launcher` service: one facade that ties accounts, versions,
//! downloads, Java, instances, loaders, Modrinth and launching together.
//! `src-tauri` calls these methods and forwards progress to the UI.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::accounts::store::FallbackTokenStore;
use crate::accounts::{AccountManager, LaunchSession};
use crate::db::Database;
use crate::download::progress::{ProgressSink, ProgressUpdate};
use crate::download::queue::{DownloadItem, DownloadOptions, DownloadQueue};
use crate::editions::{self, EditionStatus, JavaEdition};
use crate::error::{LauncherError, Result};
use crate::http::{ReqwestBackend, SharedHttp};
use crate::instances::import_export::{self, ExportOptions, ExportSummary};
use crate::instances::model::{Instance, LoaderKind};
use crate::instances::store::InstanceStore;
use crate::java::detect::{probe_java, required_java_major, JavaInstall};
use crate::java::runtime::RuntimeManager;
use crate::launch::args::{
    build_game_args, build_jvm_args, build_placeholders, launch_context, JvmPreset, QuickPlay,
};
use crate::launch::classpath::build_classpath;
use crate::launch::crash::{self, latest_crash_report, latest_log, CrashAnalysis};
use crate::launch::natives::{extract_natives, NativeJar};
use crate::launch::process::{
    spawn_game, spawn_program, ActivatedProcess, ConsoleSink, GameHandle,
};
use crate::loaders::{self, LoaderVersionInfo};
use crate::modrinth::client::{ModrinthClient, SearchQuery};
use crate::modrinth::install::{
    self as mod_install, InstalledMod, ModInstallRequest, ModInstallResult, ModManager, ModUpdate,
};
use crate::modrinth::models::{Project, SearchResponse, Version};
use crate::paths::{safe_join, AppPaths};
use crate::settings::{self, Settings};
use crate::versions::assets::{materialize_legacy_assets, object_rel_path, AssetIndexFile};
use crate::versions::libraries::{resolve_libraries, LibraryKind};
use crate::versions::manifest::{VersionManifest, VersionManifestService, VersionSummary};
use crate::versions::rules::RuleContext;
use crate::versions::version_json::{merge_versions, VersionJson};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LaunchOptions {
    /// "multiplayer:host:port", "singleplayer:world-folder" or "realms:id".
    pub quick_play: Option<String>,
    pub demo: bool,
    pub ignore_resolution: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CreateInstanceRequest {
    /// Edition id: "java" (default) or "horizon".
    pub edition: Option<String>,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    pub icon: Option<String>,
    pub accent: Option<String>,
    pub memory_mb: Option<u32>,
    pub jvm_preset: Option<String>,
    pub group: Option<String>,
}

/// Fully resolved version JSON ready to launch or install.
#[derive(Clone, Debug)]
pub struct ResolvedVersion {
    pub requested_id: String,
    pub jar_id: String,
    pub json: VersionJson,
}

/// Everything downloaded/collected for one version.
#[derive(Clone, Debug)]
pub struct InstalledVersion {
    pub version_id: String,
    pub jar_id: String,
    pub client_jar: PathBuf,
    pub classpath_jars: Vec<PathBuf>,
    pub native_jars: Vec<NativeJar>,
    pub json: VersionJson,
    pub java_major: u32,
    pub java_component: Option<String>,
    pub log_config: Option<(PathBuf, String)>,
    pub legacy_map_to_resources: bool,
    pub asset_index_id: Option<String>,
}

#[derive(Clone, Debug)]
pub enum InstallReport {
    Java {
        version_id: String,
        java: JavaInstall,
        java_required_major: u32,
        installed: Box<InstalledVersion>,
    },
    Horizon {
        install: editions::horizon::HorizonInstall,
    },
    Bedrock {
        install: editions::bedrock::BedrockInstall,
    },
}

pub struct LaunchedGame {
    pub instance_id: String,
    pub process: GameHandle,
    /// Temporary natives folder to clean up when the game exits. Horizon
    /// launches directly and needs none.
    pub natives_dir: Option<PathBuf>,
    pub started: Instant,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameExit {
    pub instance_id: String,
    pub exit_code: Option<i32>,
    pub crashed: bool,
    pub analysis: Option<CrashAnalysis>,
    pub crash_report_path: Option<String>,
    pub latest_log_path: Option<String>,
    pub ran_secs: u64,
}

pub struct Launcher {
    pub paths: AppPaths,
    pub db: Arc<Database>,
    pub http: SharedHttp,
    pub accounts: AccountManager,
    pub instances: InstanceStore,
    pub manifest: VersionManifestService,
    pub modrinth: ModrinthClient,
    queue: DownloadQueue,
    ms_client_id: Option<String>,
}

impl Launcher {
    pub fn new(paths: AppPaths, db: Arc<Database>) -> Result<Self> {
        paths.ensure()?;
        let http: SharedHttp = Arc::new(ReqwestBackend::new()?);
        let tokens = Arc::new(FallbackTokenStore::new(
            paths.tokens_file(),
            paths.tokens_key_file(),
        ));
        let ms_client_id = settings::load_ms_client_id(&paths);
        let accounts = AccountManager::new(db.clone(), tokens, http.clone(), ms_client_id.clone());
        let instances = InstanceStore::new(paths.clone(), db.clone());
        let manifest = VersionManifestService::new(http.clone(), paths.meta_cache_dir());
        let modrinth = ModrinthClient::new(http.clone(), Some(db.clone()));
        let queue = DownloadQueue::new()?;
        Ok(Self {
            paths,
            db,
            http,
            accounts,
            instances,
            manifest,
            modrinth,
            queue,
            ms_client_id,
        })
    }

    pub fn ms_client_configured(&self) -> bool {
        self.ms_client_id.is_some()
    }

    // ---- settings ----

    pub fn settings(&self) -> Result<Settings> {
        settings::load_settings(&self.db)
    }

    pub fn update_settings(&self, new_settings: Settings) -> Result<Settings> {
        let sanitized = new_settings.sanitize();
        settings::save_settings(&self.db, &sanitized)?;
        Ok(sanitized)
    }

    fn download_concurrency(&self) -> usize {
        self.settings()
            .map(|s| s.download_concurrency.clamp(1, 32))
            .unwrap_or(12)
    }

    // ---- versions ----

    pub async fn version_manifest(&self, force_refresh: bool) -> Result<VersionManifest> {
        self.manifest.get(force_refresh).await
    }

    /// Releases, or releases + snapshots when `include_snapshots` is true.
    pub async fn list_versions(
        &self,
        include_snapshots: bool,
        force_refresh: bool,
    ) -> Result<Vec<VersionSummary>> {
        let manifest = self.manifest.get(force_refresh).await?;
        Ok(manifest
            .playable(include_snapshots)
            .into_iter()
            .cloned()
            .collect())
    }

    fn local_version_json_path(&self, id: &str) -> Result<PathBuf> {
        if !valid_version_id(id) {
            return Err(LauncherError::InvalidInput(format!(
                "invalid version id: {id}"
            )));
        }
        Ok(self.paths.version_dir(id).join(format!("{id}.json")))
    }

    async fn load_version_entry(
        &self,
        manifest: &VersionManifest,
        id: &str,
    ) -> Result<VersionJson> {
        let local = self.local_version_json_path(id)?;
        if local.is_file() {
            let text = std::fs::read_to_string(&local)?;
            return VersionJson::parse(&text);
        }
        let summary = manifest.find(id).ok_or_else(|| {
            LauncherError::NotFound(format!(
                "Minecraft version {id} was not found. It may need a refresh of the version list."
            ))
        })?;
        let resp = self
            .http
            .send(crate::http::HttpRequest::get(&summary.url))
            .await?;
        if !resp.is_success() {
            return Err(LauncherError::HttpStatus {
                status: resp.status,
                url: summary.url.clone(),
            });
        }
        if let Some(want) = &summary.sha1 {
            let got = crate::download::verify::sha1_bytes(resp.body.as_bytes());
            if !got.eq_ignore_ascii_case(want) {
                return Err(LauncherError::HashMismatch {
                    path: summary.url.clone(),
                    expected: want.clone(),
                    actual: got,
                });
            }
        }
        let json = VersionJson::parse(&resp.body)?;
        write_atomic(&local, resp.body.as_bytes())?;
        Ok(json)
    }

    /// Resolve a version id (vanilla or a loader profile with `inheritsFrom`)
    /// into a single merged version JSON.
    pub async fn resolve_version(
        &self,
        version_id: &str,
        force_refresh: bool,
    ) -> Result<ResolvedVersion> {
        let manifest = self.manifest.get(force_refresh).await?;
        let mut chain: Vec<VersionJson> = Vec::new();
        let mut current = version_id.to_string();
        for _ in 0..6 {
            let json = self.load_version_entry(&manifest, &current).await?;
            let next = json.inherits_from.clone().filter(|s| !s.is_empty());
            chain.push(json);
            match next {
                Some(parent) => current = parent,
                None => break,
            }
        }
        let root = chain.last().unwrap();
        let mut jar_id = root.id.clone();
        for v in &chain {
            if let Some(j) = &v.jar {
                if !j.is_empty() {
                    jar_id = j.clone();
                    break;
                }
            }
        }
        let mut merged = chain.pop().unwrap();
        while let Some(child) = chain.pop() {
            merged = merge_versions(&merged, &child);
        }
        Ok(ResolvedVersion {
            requested_id: version_id.to_string(),
            jar_id,
            json: merged,
        })
    }

    /// Install a loader profile JSON into the shared versions folder.
    fn save_profile_json(&self, json: &VersionJson) -> Result<String> {
        let id = json.id.clone();
        let path = self.local_version_json_path(&id)?;
        let text = serde_json::to_string_pretty(json)?;
        write_atomic(&path, text.as_bytes())?;
        Ok(id)
    }

    /// Download everything one version needs (client jar, libraries, natives,
    /// asset index + objects, logging config) into the shared cache.
    pub async fn install_version(
        &self,
        version_id: &str,
        progress: ProgressSink,
        task_id: &str,
        label: &str,
        cancel: CancellationToken,
    ) -> Result<InstalledVersion> {
        let resolved = self.resolve_version(version_id, false).await?;
        let json = resolved.json.clone();
        let jar_id = resolved.jar_id.clone();
        let ctx = RuleContext::current();
        let libraries = resolve_libraries(json.libraries(), &ctx);

        let mut items: Vec<DownloadItem> = Vec::new();
        let client_jar = self
            .paths
            .version_dir(&jar_id)
            .join(format!("{jar_id}.jar"));
        if let Some(dl) = json.downloads.as_ref().and_then(|d| d.client.as_ref()) {
            if !dl.url.is_empty() {
                let mut item = DownloadItem::new(dl.url.clone(), client_jar.clone())
                    .label(format!("{jar_id}.jar"));
                if let Some(s) = &dl.sha1 {
                    item = item.sha1(s.clone());
                }
                items.push(item.size(dl.size));
            }
        }

        let mut classpath_jars: Vec<PathBuf> = Vec::new();
        let mut native_jars: Vec<NativeJar> = Vec::new();
        for lib in &libraries {
            let dest = safe_join(&self.paths.libraries_dir(), &lib.path)?;
            match lib.kind {
                LibraryKind::Classpath => classpath_jars.push(dest.clone()),
                LibraryKind::Native => native_jars.push(NativeJar::new(
                    dest.clone(),
                    lib.extract
                        .as_ref()
                        .map(|e| e.exclude.clone())
                        .unwrap_or_default(),
                )),
            }
            if !lib.url.is_empty() {
                let mut item = DownloadItem::new(lib.url.clone(), dest).label(lib.name.clone());
                if let Some(s) = &lib.sha1 {
                    item = item.sha1(s.clone());
                }
                items.push(item.size(lib.size));
            }
        }

        let mut asset_index_id: Option<String> = None;
        if let Some(ai) = &json.asset_index {
            let index_path = self.index_file_path(&ai.id);
            if !ai.url.is_empty() {
                let mut item = DownloadItem::new(ai.url.clone(), index_path)
                    .label(format!("Asset index {}", ai.id));
                if let Some(s) = &ai.sha1 {
                    item = item.sha1(s.clone());
                }
                items.push(item.size(ai.size));
            }
            asset_index_id = Some(ai.id.clone());
        }

        let mut log_config: Option<(PathBuf, String)> = None;
        if let Some(client) = json.logging.as_ref().and_then(|l| l.client.as_ref()) {
            let dest = self
                .paths
                .log_configs_dir()
                .join(sanitize_component(&client.file.id));
            let mut item = DownloadItem::new(client.file.url.clone(), dest.clone())
                .label(client.file.id.clone());
            if let Some(s) = &client.file.sha1 {
                item = item.sha1(s.clone());
            }
            items.push(item.size(client.file.size));
            log_config = Some((dest, client.argument.clone()));
        }

        let opts = DownloadOptions {
            concurrency: self.download_concurrency(),
            ..Default::default()
        };
        let main_label = if label.is_empty() {
            format!("Preparing Minecraft {version_id}")
        } else {
            label.to_string()
        };
        self.queue
            .run(
                items,
                opts.clone(),
                progress.clone(),
                task_id,
                &main_label,
                cancel.clone(),
            )
            .await?;

        // Asset objects (deduplicated by hash).
        let mut legacy_map_to_resources = false;
        if let Some(ai_id) = &asset_index_id {
            let index_path = self.index_file_path(ai_id);
            if index_path.is_file() {
                let text = std::fs::read_to_string(&index_path)?;
                let index = AssetIndexFile::parse(&text)?;
                let objects_dir = self.paths.objects_dir();
                let mut object_items = Vec::with_capacity(index.objects.len());
                for (obj, url) in index.unique_objects() {
                    let dest = objects_dir.join(object_rel_path(&obj.hash));
                    object_items.push(
                        DownloadItem::new(url, dest)
                            .sha1(obj.hash.clone())
                            .size(Some(obj.size))
                            // Content-addressed: the file name is the hash.
                            .trust_size()
                            .label("assets"),
                    );
                }
                if !object_items.is_empty() {
                    self.queue
                        .run(
                            object_items,
                            opts,
                            progress.clone(),
                            task_id,
                            &format!("Checking assets for {version_id}"),
                            cancel.clone(),
                        )
                        .await?;
                }
                if index.needs_legacy_layout() {
                    let virtual_dir = self.paths.virtual_assets_dir(&sanitize_component(ai_id));
                    materialize_legacy_assets(&index, &objects_dir, &virtual_dir)?;
                }
                legacy_map_to_resources = index.map_to_resources;
            }
        }

        Ok(InstalledVersion {
            version_id: version_id.to_string(),
            jar_id,
            client_jar,
            classpath_jars,
            native_jars,
            java_major: required_java_major(&json),
            java_component: json.java_version.as_ref().and_then(|j| j.component.clone()),
            log_config,
            legacy_map_to_resources,
            asset_index_id,
            json,
        })
    }

    fn index_file_path(&self, index_id: &str) -> PathBuf {
        self.paths
            .indexes_dir()
            .join(format!("{}.json", sanitize_component(index_id)))
    }

    // ---- loaders ----

    pub async fn loader_versions(
        &self,
        loader: LoaderKind,
        mc_version: &str,
    ) -> Result<Vec<LoaderVersionInfo>> {
        match loader {
            LoaderKind::Vanilla => Ok(Vec::new()),
            LoaderKind::Fabric => {
                loaders::fabric::list_loader_versions(self.http.as_ref(), mc_version).await
            }
            LoaderKind::Quilt => {
                loaders::quilt::list_loader_versions(self.http.as_ref(), mc_version).await
            }
            LoaderKind::NeoForge => {
                loaders::neoforge::list_loader_versions(self.http.as_ref(), mc_version).await
            }
            LoaderKind::Forge => {
                loaders::forge::list_loader_versions(self.http.as_ref(), mc_version).await
            }
        }
    }

    /// Make sure the version JSON for the instance's loader exists in the
    /// shared versions folder and return its version id.
    async fn prepare_loader(
        &self,
        instance: &Instance,
        progress: &ProgressSink,
        task_id: &str,
        cancel: &CancellationToken,
    ) -> Result<String> {
        match instance.loader {
            LoaderKind::Vanilla => Ok(instance.mc_version.clone()),
            LoaderKind::Fabric | LoaderKind::Quilt => {
                let lv = instance.loader_version.clone().ok_or_else(|| {
                    LauncherError::InvalidInput(format!(
                        "This instance uses {} but no loader version is set. Choose a loader version in the instance settings.",
                        instance.loader.display_name()
                    ))
                })?;
                let profile = if instance.loader == LoaderKind::Fabric {
                    loaders::fabric::fetch_profile(self.http.as_ref(), &instance.mc_version, &lv)
                        .await?
                } else {
                    loaders::quilt::fetch_profile(self.http.as_ref(), &instance.mc_version, &lv)
                        .await?
                };
                self.save_profile_json(&profile)
            }
            LoaderKind::NeoForge | LoaderKind::Forge => {
                let mc = instance.mc_version.clone();
                let lv = instance.loader_version.clone().ok_or_else(|| {
                    LauncherError::InvalidInput(format!(
                        "This instance uses {} but no loader version is set. Choose a loader version in the instance settings.",
                        instance.loader.display_name()
                    ))
                })?;
                if let Some(existing) = &instance.resolved_version_id {
                    if valid_version_id(existing)
                        && self
                            .paths
                            .version_dir(existing)
                            .join(format!("{existing}.json"))
                            .is_file()
                        && existing
                            .to_ascii_lowercase()
                            .contains(&lv.to_ascii_lowercase())
                    {
                        return Ok(existing.clone());
                    }
                }
                if let Some(id) = loaders::find_installed_version(&self.paths, &mc, instance.loader)
                {
                    if id.to_ascii_lowercase().contains(&lv.to_ascii_lowercase()) {
                        return Ok(id);
                    }
                }
                self.emit_stage(
                    progress,
                    task_id,
                    "loader",
                    &format!(
                        "Preparing {} {} for Minecraft {}",
                        instance.loader.display_name(),
                        lv,
                        mc
                    ),
                );
                // Installers need the vanilla version JSON, client jar and libraries.
                let vanilla = self
                    .install_version(
                        &mc,
                        progress.clone(),
                        task_id,
                        &format!("Preparing Minecraft {mc}"),
                        cancel.clone(),
                    )
                    .await?;
                let java = self
                    .ensure_java_for(
                        instance,
                        vanilla.java_major,
                        vanilla.java_component.as_deref(),
                        progress.clone(),
                        task_id,
                        cancel.clone(),
                    )
                    .await?;
                self.emit_stage(
                    progress,
                    task_id,
                    "loader",
                    &format!("Installing {} {}", instance.loader.display_name(), lv),
                );
                let id = if instance.loader == LoaderKind::NeoForge {
                    loaders::neoforge::install(
                        self.http.clone(),
                        &self.queue,
                        &java.path,
                        &self.paths,
                        &mc,
                        &lv,
                        progress.clone(),
                        task_id,
                        cancel.clone(),
                    )
                    .await?
                } else {
                    loaders::forge::install(
                        self.http.clone(),
                        &self.queue,
                        &java.path,
                        &self.paths,
                        &mc,
                        &lv,
                        progress.clone(),
                        task_id,
                        cancel.clone(),
                    )
                    .await?
                };
                Ok(id)
            }
        }
    }

    fn emit_stage(&self, sink: &ProgressSink, task_id: &str, stage: &str, message: &str) {
        sink.emit(ProgressUpdate {
            task_id: task_id.to_string(),
            label: message.to_string(),
            stage: stage.to_string(),
            message: Some(message.to_string()),
            ..Default::default()
        });
    }

    // ---- Java ----

    pub fn detected_java(&self) -> Vec<JavaInstall> {
        let mut all = crate::java::detect::detect_installed();
        let managed = RuntimeManager::new(self.http.clone(), self.paths.clone()).managed_runtimes();
        for m in managed {
            if !all.iter().any(|j| j.path == m.path) {
                all.push(m);
            }
        }
        all
    }

    fn java_from_override(&self, path: &Path, required_major: u32) -> Result<JavaInstall> {
        // Accept either the executable or a Java home directory.
        let exe = if path.is_dir() {
            let name = format!("java{}", crate::versions::rules::current_os().exe_suffix());
            let bin = path.join("bin").join(&name);
            if bin.is_file() {
                bin
            } else {
                let mac = path.join("Contents/Home/bin").join(&name);
                if mac.is_file() {
                    mac
                } else {
                    bin
                }
            }
        } else {
            path.to_path_buf()
        };
        let install = probe_java(&exe, "custom", false).ok_or_else(|| {
            LauncherError::Java(format!(
                "The selected Java does not work: {}",
                path.display()
            ))
        })?;
        if install.major < required_major {
            return Err(LauncherError::Java(format!(
                "This version needs Java {required_major}, but the selected Java is version {}. Choose a newer Java or clear the override.",
                install.version
            )));
        }
        Ok(install)
    }

    /// Find or download a suitable Java runtime for the instance.
    pub async fn ensure_java_for(
        &self,
        instance: &Instance,
        required_major: u32,
        component: Option<&str>,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<JavaInstall> {
        if let Some(path) = instance.java_path.as_deref().filter(|p| !p.is_empty()) {
            return self.java_from_override(Path::new(path), required_major);
        }
        if let Ok(settings) = self.settings() {
            if let Some(path) = settings
                .default_java_path
                .as_deref()
                .filter(|p| !p.is_empty())
            {
                if let Ok(java) = self.java_from_override(Path::new(path), required_major) {
                    return Ok(java);
                }
            }
        }
        let manager = RuntimeManager::new(self.http.clone(), self.paths.clone());
        manager
            .ensure_java(required_major, component, progress, task_id, cancel)
            .await
    }

    /// Ensure everything an instance needs is installed (version, loader,
    /// loader libraries, assets, Java).
    pub async fn install_instance(
        &self,
        instance_id: &str,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<InstallReport> {
        let mut instance = self.instances.get(instance_id)?;
        if instance.edition == "bedrock" {
            editions::ensure_implemented("bedrock")?;
            let install =
                editions::bedrock::detect().ok_or_else(editions::bedrock::not_installed_error)?;
            self.emit_stage(
                &progress,
                task_id,
                "prepare",
                "Minecraft: Bedrock Edition is installed",
            );
            return Ok(InstallReport::Bedrock { install });
        }
        if instance.edition == "horizon" {
            editions::ensure_implemented("horizon")?;
            let install =
                editions::horizon::detect().ok_or_else(editions::horizon::not_ready_error)?;
            std::fs::create_dir_all(&install.game_home)?;
            self.emit_stage(
                &progress,
                task_id,
                "prepare",
                &format!(
                    "Horizon {} · Minecraft {} is ready",
                    install.version, install.mc_version
                ),
            );
            if instance.mc_version != install.mc_version {
                instance.mc_version = install.mc_version.clone();
                self.instances.save(&instance)?;
            }
            return Ok(InstallReport::Horizon { install });
        }
        editions::ensure_implemented(&instance.edition)?;
        let version_id = self
            .prepare_loader(&instance, &progress, task_id, &cancel)
            .await?;
        if instance.resolved_version_id.as_deref() != Some(version_id.as_str()) {
            instance.resolved_version_id = Some(version_id.clone());
            self.instances.save(&instance)?;
        }
        self.emit_stage(
            &progress,
            task_id,
            "download",
            &format!("Checking files for {version_id}"),
        );
        let installed = self
            .install_version(&version_id, progress.clone(), task_id, "", cancel.clone())
            .await?;
        let java_required_major = installed.java_major;
        let java = self
            .ensure_java_for(
                &instance,
                java_required_major,
                installed.java_component.as_deref(),
                progress.clone(),
                task_id,
                cancel,
            )
            .await?;
        Ok(InstallReport::Java {
            version_id,
            java,
            java_required_major,
            installed: Box::new(installed),
        })
    }

    // ---- launching ----

    /// Launch an instance with an account id (normal Play button path).
    #[allow(clippy::too_many_arguments)]
    pub async fn launch_instance(
        &self,
        instance_id: &str,
        account_id: &str,
        options: LaunchOptions,
        console: ConsoleSink,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<LaunchedGame> {
        // Bedrock signs in with its own Xbox account inside the game, so a
        // Lapis account is not needed to start it.
        if self.instances.get(instance_id)?.edition == "bedrock" {
            return self
                .launch_bedrock(instance_id, progress, task_id, cancel)
                .await;
        }
        let account = self
            .accounts
            .store
            .get(account_id)?
            .ok_or_else(|| LauncherError::NotFound("account".into()))?;
        let session = self.accounts.launch_session(&account).await?;
        tracing::info!(target: "lapis::auth", "launch session: {}", session.redacted_summary());
        self.launch_with_session(
            instance_id,
            session,
            options,
            console,
            progress,
            task_id,
            cancel,
        )
        .await
    }

    /// Launch using an already prepared session (used by the Edition trait).
    #[allow(clippy::too_many_arguments)]
    pub async fn launch_with_session(
        &self,
        instance_id: &str,
        session: LaunchSession,
        options: LaunchOptions,
        console: ConsoleSink,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<LaunchedGame> {
        let instance = self.instances.get(instance_id)?;
        if instance.edition == "bedrock" {
            return self
                .launch_bedrock(instance_id, progress, task_id, cancel)
                .await;
        }
        if instance.edition == "horizon" {
            return self
                .launch_horizon(
                    instance_id,
                    session,
                    options,
                    console,
                    progress,
                    task_id,
                    cancel,
                )
                .await;
        }
        editions::unsupported_edition(&instance.edition)?;
        let report = self
            .install_instance(instance_id, progress.clone(), task_id, cancel.clone())
            .await?;
        // Reload: install_instance may have saved the resolved version id.
        let instance = self.instances.get(instance_id)?;
        let InstallReport::Java {
            java, installed, ..
        } = report
        else {
            return Err(LauncherError::Other(
                "Expected a Java install report for a Java instance.".into(),
            ));
        };
        let installed = *installed;
        let json = &installed.json;
        let game_dir = instance.game_dir(&self.paths);
        std::fs::create_dir_all(&game_dir)?;

        let natives_dir = self.paths.cache_dir.join("natives").join(format!(
            "{}-{}",
            instance.id,
            uuid::Uuid::new_v4().simple()
        ));
        if natives_dir.exists() {
            let _ = std::fs::remove_dir_all(&natives_dir);
        }
        extract_natives(&installed.native_jars, &natives_dir)?;

        // Pre-1.6 layout: assets copied to `<game dir>/resources`.
        if installed.legacy_map_to_resources {
            if let Some(ai) = &installed.asset_index_id {
                if let Ok(text) = std::fs::read_to_string(self.index_file_path(ai)) {
                    if let Ok(index) = AssetIndexFile::parse(&text) {
                        let _ = materialize_legacy_assets(
                            &index,
                            &self.paths.objects_dir(),
                            &game_dir.join("resources"),
                        );
                    }
                }
            }
        }

        let quick_play = parse_launch_quick_play(&options)?;
        let resolution = if options.ignore_resolution {
            None
        } else {
            instance.resolution
        };
        let ctx = launch_context(resolution, quick_play.as_ref(), options.demo);
        let os = crate::versions::rules::current_os();
        let classpath = build_classpath(&installed.classpath_jars, &installed.client_jar, os);
        let version_name = instance.version_id();
        let vars = build_placeholders(
            json,
            &session,
            &version_name,
            &game_dir,
            &self.paths.assets_dir(),
            &natives_dir,
            &classpath,
            resolution,
        );
        let preset = JvmPreset::parse(&instance.jvm_preset);
        let log_cfg = installed
            .log_config
            .as_ref()
            .map(|(p, a)| (a.as_str(), p.as_path()));
        let jvm_args = build_jvm_args(
            json,
            &ctx,
            &vars,
            instance.memory_mb,
            instance.min_memory_mb,
            preset,
            &instance.jvm_args,
            log_cfg,
        );
        let game_args = build_game_args(json, &ctx, &vars, quick_play.as_ref(), options.demo)?;
        let main_class = json.main_class.clone().ok_or_else(|| {
            LauncherError::InvalidInput(format!(
                "Version {} has no main class.",
                installed.version_id
            ))
        })?;

        self.emit_stage(&progress, task_id, "launch", "Starting Minecraft");
        let process = spawn_game(
            &java.path,
            &jvm_args,
            &main_class,
            &game_args,
            &game_dir,
            &[],
            console,
        )?;
        tracing::info!(
            target: "lapis::launch",
            instance = %instance.id,
            pid = ?process.pid,
            "started: {}",
            process.command_preview
        );
        let _ = self.instances.touch_last_played(instance_id);
        Ok(LaunchedGame {
            instance_id: instance.id.clone(),
            process: process.into(),
            natives_dir: Some(natives_dir),
            started: Instant::now(),
        })
    }

    /// Horizon: launch the installed `horizon-client` executable directly.
    #[allow(clippy::too_many_arguments)]
    async fn launch_horizon(
        &self,
        instance_id: &str,
        session: LaunchSession,
        options: LaunchOptions,
        console: ConsoleSink,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<LaunchedGame> {
        let report = self
            .install_instance(instance_id, progress.clone(), task_id, cancel)
            .await?;
        let InstallReport::Horizon { install } = report else {
            return Err(LauncherError::Other(
                "Expected a Horizon install report for a Horizon instance.".into(),
            ));
        };
        let instance = self.instances.get(instance_id)?;
        std::fs::create_dir_all(&install.game_home)?;
        let quick_play = parse_launch_quick_play(&options)?;
        if matches!(quick_play, Some(QuickPlay::Realms(_))) {
            return Err(LauncherError::Unsupported(
                "Horizon does not support Realms quick play yet.".into(),
            ));
        }
        let resolution = if options.ignore_resolution {
            None
        } else {
            instance.resolution
        };
        let session_file = if editions::horizon::needs_session_file(&session) {
            Some(editions::horizon::write_session_file(
                &self.paths.cache_dir.join("horizon-sessions"),
                &session,
            )?)
        } else {
            None
        };
        let args = editions::horizon::build_launch_args(
            &install,
            &session.username,
            session_file.as_deref(),
            resolution,
            quick_play.as_ref(),
        );
        let env = vec![(
            "HORIZON_HOME".to_string(),
            install.game_home.to_string_lossy().to_string(),
        )];
        self.emit_stage(&progress, task_id, "launch", "Starting Horizon");
        let process = match spawn_program(&install.game, &args, &install.game_home, &env, console) {
            Ok(process) => process,
            Err(e) => {
                if let Some(path) = &session_file {
                    let _ = std::fs::remove_file(path);
                }
                return Err(e);
            }
        };
        // Horizon reads the session file once and deletes it; clean it up if
        // the game exits before reading it.
        if let Some(path) = session_file {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_secs(120)).await;
                let _ = std::fs::remove_file(path);
            });
        }
        tracing::info!(
            target: "lapis::launch",
            instance = %instance.id,
            pid = ?process.pid,
            horizon = %install.version,
            "started: {}",
            process.command_preview
        );
        let _ = self.instances.touch_last_played(instance_id);
        Ok(LaunchedGame {
            instance_id: instance.id.clone(),
            process: process.into(),
            natives_dir: None,
            started: Instant::now(),
        })
    }

    /// Bedrock: activate the installed Microsoft Store app.
    ///
    /// The game is a sandboxed package, so Lapis passes no arguments, tokens
    /// or files. Windows reports the process id, which we watch for exit.
    #[allow(clippy::too_many_arguments)]
    async fn launch_bedrock(
        &self,
        instance_id: &str,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<LaunchedGame> {
        editions::ensure_implemented("bedrock")?;
        if cancel.is_cancelled() {
            return Err(LauncherError::Cancelled);
        }
        let install =
            editions::bedrock::detect().ok_or_else(editions::bedrock::not_installed_error)?;
        self.emit_stage(
            &progress,
            task_id,
            "launch",
            "Starting Minecraft: Bedrock Edition",
        );
        let pid = editions::bedrock::activate(&install)?;
        let instance = self.instances.get(instance_id)?;
        tracing::info!(
            target: "lapis::launch",
            instance = %instance.id,
            pid,
            package = %install.aumid,
            "activated Bedrock Store app"
        );
        let _ = self.instances.touch_last_played(instance_id);
        Ok(LaunchedGame {
            instance_id: instance.id.clone(),
            process: GameHandle::Activated(ActivatedProcess {
                pid: Some(pid),
                command_preview: format!("Activate {}", install.aumid),
                started: Instant::now(),
            }),
            natives_dir: None,
            started: Instant::now(),
        })
    }

    /// Game directory used for saves, logs, crash reports and "open folder".
    /// Horizon keeps its data in the shared Horizon game home; Java uses the
    /// instance's isolated `minecraft/` folder.
    pub fn effective_game_dir(&self, instance: &Instance) -> PathBuf {
        if instance.edition == "horizon" {
            editions::horizon::detect()
                .map(|install| install.game_home)
                .or_else(editions::horizon::game_home)
                .unwrap_or_else(|| instance.game_dir(&self.paths))
        } else {
            instance.game_dir(&self.paths)
        }
    }

    /// Wait for the game to exit, analyse a crash, record play time and clean
    /// up the temporary natives folder.
    pub async fn wait_for_game(&self, mut game: LaunchedGame) -> GameExit {
        let activated = game.process.is_activated();
        let exit_code = game.process.wait().await.unwrap_or(None);
        let output = game.process.output_text();
        let analysis = if activated {
            None
        } else {
            crash::analyze(exit_code, &output)
        };
        // Store-app exit codes are less meaningful; only a real non-zero code
        // counts as a crash there.
        let crashed = if activated {
            exit_code.is_some_and(|code| code != 0)
        } else {
            exit_code != Some(0)
        };
        let ran_secs = game.process.started().elapsed().as_secs();
        let game_dir = self
            .instances
            .get(&game.instance_id)
            .ok()
            .map(|i| self.effective_game_dir(&i));
        let crash_report_path = game_dir.as_deref().and_then(latest_crash_report);
        let latest_log_path = game_dir.as_deref().and_then(latest_log);
        let _ = self.instances.record_playtime(&game.instance_id, ran_secs);
        if let Some(natives_dir) = &game.natives_dir {
            let _ = std::fs::remove_dir_all(natives_dir);
        }
        GameExit {
            instance_id: game.instance_id.clone(),
            exit_code,
            crashed,
            analysis,
            crash_report_path: crash_report_path.map(|p| p.to_string_lossy().to_string()),
            latest_log_path: latest_log_path.map(|p| p.to_string_lossy().to_string()),
            ran_secs,
        }
    }

    // ---- instances ----

    pub fn create_instance(&self, req: CreateInstanceRequest) -> Result<Instance> {
        let name = req.name.trim();
        if name.is_empty() {
            return Err(LauncherError::InvalidInput(
                "Give the instance a name.".into(),
            ));
        }
        let edition = req
            .edition
            .as_deref()
            .unwrap_or("java")
            .trim()
            .to_ascii_lowercase();
        editions::ensure_implemented(&edition)?;
        let mc_version = if edition == "horizon" {
            let install =
                editions::horizon::detect().ok_or_else(editions::horizon::not_ready_error)?;
            install.mc_version
        } else if edition == "bedrock" {
            editions::bedrock::detect()
                .ok_or_else(editions::bedrock::not_installed_error)?
                .version
                .unwrap_or_else(|| "Bedrock".to_string())
        } else {
            if req.mc_version.trim().is_empty() {
                return Err(LauncherError::InvalidInput(
                    "Pick a Minecraft version.".into(),
                ));
            }
            if !valid_version_id(req.mc_version.trim()) {
                return Err(LauncherError::InvalidInput(
                    "Invalid Minecraft version id.".into(),
                ));
            }
            req.mc_version.trim().to_string()
        };
        let settings = self.settings().unwrap_or_default();
        let mut instance = Instance::new(name, &mc_version);
        instance.edition = edition.clone();
        if edition == "horizon" || edition == "bedrock" {
            // Store/Horizon editions do not use Java mod loaders.
            instance.loader = LoaderKind::Vanilla;
            instance.loader_version = None;
        } else {
            instance.loader = req.loader;
            instance.loader_version = req.loader_version.filter(|v| !v.trim().is_empty());
        }
        instance.icon = req.icon.filter(|i| !i.trim().is_empty());
        instance.accent = req.accent;
        instance.memory_mb = req.memory_mb.unwrap_or(settings.default_memory_mb);
        instance.jvm_preset = req.jvm_preset.unwrap_or(settings.jvm_preset).to_string();
        instance.group = req.group;
        instance.sort_order = self.instances.next_sort_order();
        self.instances.create(instance)
    }

    pub fn export_instance(
        &self,
        instance_id: &str,
        dest: &Path,
        opts: &ExportOptions,
    ) -> Result<ExportSummary> {
        let instance = self.instances.get(instance_id)?;
        import_export::export_instance(&self.instances, &instance, dest, opts)
    }

    pub fn import_lapis_export(&self, archive: &Path) -> Result<Instance> {
        import_export::import_lapis_export(&self.instances, archive)
    }

    pub fn import_prism_instance(&self, dir: &Path) -> Result<Instance> {
        import_export::import_prism_instance(&self.instances, dir)
    }

    // ---- mods ----

    pub fn mod_manager(&self, instance_id: &str) -> Result<ModManager> {
        let instance = self.instances.get(instance_id)?;
        Ok(ModManager::new(instance.game_dir(&self.paths)))
    }

    pub fn list_mods(&self, instance_id: &str) -> Result<Vec<InstalledMod>> {
        Ok(self.mod_manager(instance_id)?.list())
    }

    pub fn set_mod_enabled(
        &self,
        instance_id: &str,
        filename: &str,
        enabled: bool,
    ) -> Result<InstalledMod> {
        self.mod_manager(instance_id)?
            .set_enabled(filename, enabled)
    }

    pub fn remove_mod(&self, instance_id: &str, filename: &str) -> Result<()> {
        self.mod_manager(instance_id)?.remove(filename)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn install_mod(
        &self,
        instance_id: &str,
        project_id: &str,
        version_id: Option<String>,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<ModInstallResult> {
        let instance = self.instances.get(instance_id)?;
        if instance.loader == LoaderKind::Vanilla {
            return Err(LauncherError::InvalidInput(
                "This instance has no mod loader. Install Fabric, Quilt, NeoForge or Forge first."
                    .into(),
            ));
        }
        std::fs::create_dir_all(instance.game_dir(&self.paths).join("mods"))?;
        let req = ModInstallRequest {
            project_id: project_id.to_string(),
            version_id,
            game_version: instance.mc_version.clone(),
            loader: instance.loader,
        };
        mod_install::install_mod(
            &self.modrinth,
            &self.queue,
            &instance.game_dir(&self.paths),
            &req,
            progress,
            task_id,
            cancel,
        )
        .await
    }

    pub async fn check_mod_updates(&self, instance_id: &str) -> Result<Vec<ModUpdate>> {
        let instance = self.instances.get(instance_id)?;
        mod_install::check_updates(
            &self.modrinth,
            &instance.game_dir(&self.paths),
            instance.loader,
            &instance.mc_version,
        )
        .await
    }

    pub async fn import_modpack(
        &self,
        archive: &Path,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<Instance> {
        mod_install::install_mrpack(
            &self.modrinth,
            &self.queue,
            &self.instances,
            archive,
            progress,
            task_id,
            cancel,
        )
        .await
    }

    /// Download a .mrpack file from a Modrinth modpack project and import
    /// it as a new instance.
    pub async fn install_modpack_project(
        &self,
        project_id: &str,
        version_id: Option<String>,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<Instance> {
        let version = match version_id {
            Some(vid) => self.modrinth.version(&vid).await?,
            None => self
                .modrinth
                .project_versions(project_id, &[], &[])
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| {
                    LauncherError::NotFound(format!("No files found for modpack {project_id}."))
                })?,
        };
        let file = version.primary_file().cloned().ok_or_else(|| {
            LauncherError::NotFound("The modpack has no downloadable file.".into())
        })?;
        let safe_name = file
            .filename
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("modpack.mrpack")
            .to_string();
        if !safe_name.ends_with(".mrpack") {
            return Err(LauncherError::InvalidInput(
                "This Modrinth project is not a .mrpack modpack.".into(),
            ));
        }
        let dest = self.paths.cache_dir.join("modpacks").join(&safe_name);
        self.queue
            .run(
                vec![DownloadItem::new(file.url.clone(), dest.clone())
                    .sha1(file.hashes.sha1.clone())
                    .sha512(file.hashes.sha512.clone())
                    .size(if file.size > 0 { Some(file.size) } else { None })
                    .label(safe_name.clone())],
                DownloadOptions {
                    concurrency: 1,
                    ..Default::default()
                },
                progress.clone(),
                task_id,
                &format!("Downloading {}", version.name),
                cancel.clone(),
            )
            .await?;
        self.import_modpack(&dest, progress, task_id, cancel).await
    }

    /// Install a resource pack or shader pack zip from Modrinth into an
    /// instance's `resourcepacks/` or `shaderpacks/` folder.
    #[allow(clippy::too_many_arguments)]
    pub async fn install_extra_file(
        &self,
        instance_id: &str,
        project_id: &str,
        version_id: Option<String>,
        folder: &str,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<InstalledMod> {
        if !matches!(folder, "resourcepacks" | "shaderpacks") {
            return Err(LauncherError::InvalidInput(format!(
                "unsupported target folder: {folder}"
            )));
        }
        let instance = self.instances.get(instance_id)?;
        let version = match version_id {
            Some(vid) => self.modrinth.version(&vid).await?,
            None => {
                let mut versions = self
                    .modrinth
                    .project_versions(project_id, &[], std::slice::from_ref(&instance.mc_version))
                    .await?;
                if versions.is_empty() {
                    versions = self.modrinth.project_versions(project_id, &[], &[]).await?;
                }
                versions.into_iter().next().ok_or_else(|| {
                    LauncherError::NotFound(format!("No files found for project {project_id}."))
                })?
            }
        };
        let file = version.primary_file().cloned().ok_or_else(|| {
            LauncherError::NotFound("The project has no downloadable file.".into())
        })?;
        let safe_name = file
            .filename
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or("")
            .to_string();
        if safe_name.is_empty()
            || safe_name.contains("..")
            || !safe_name.to_ascii_lowercase().ends_with(".zip")
        {
            return Err(LauncherError::InvalidInput(
                "The project file is not a .zip archive.".into(),
            ));
        }
        let dir = instance.game_dir(&self.paths).join(folder);
        std::fs::create_dir_all(&dir)?;
        let dest = dir.join(&safe_name);
        self.queue
            .run(
                vec![DownloadItem::new(file.url.clone(), dest)
                    .sha1(file.hashes.sha1.clone())
                    .sha512(file.hashes.sha512.clone())
                    .size(if file.size > 0 { Some(file.size) } else { None })
                    .label(safe_name.clone())],
                DownloadOptions {
                    concurrency: 1,
                    ..Default::default()
                },
                progress,
                task_id,
                &format!("Downloading {}", version.name),
                cancel,
            )
            .await?;
        Ok(InstalledMod {
            filename: safe_name,
            project_id: Some(project_id.to_string()),
            version_id: Some(version.id),
            name: project_id.to_string(),
            version_number: Some(version.version_number),
            sha1: Some(file.hashes.sha1),
            enabled: true,
            source: "modrinth".into(),
            installed_at: crate::time::now_rfc3339(),
        })
    }

    // ---- Modrinth browsing ----

    pub async fn search_modrinth(&self, query: &SearchQuery) -> Result<SearchResponse> {
        self.modrinth.search(query).await
    }

    pub async fn modrinth_project(&self, id_or_slug: &str) -> Result<Project> {
        self.modrinth.project(id_or_slug).await
    }

    /// Versions of a project compatible with an instance (or a raw filter).
    pub async fn modrinth_versions(
        &self,
        project_id: &str,
        loader: Option<LoaderKind>,
        game_version: Option<&str>,
    ) -> Result<Vec<Version>> {
        let loaders = loader.map(loaders_for).unwrap_or_default();
        let versions = match game_version {
            Some(v) => {
                self.modrinth
                    .project_versions(project_id, &loaders, &[v.to_string()])
                    .await?
            }
            None => {
                self.modrinth
                    .project_versions(project_id, &loaders, &[])
                    .await?
            }
        };
        Ok(versions)
    }

    // ---- catalog ----

    pub fn edition_catalog(&self) -> Vec<EditionStatus> {
        editions::edition_catalog()
    }

    pub fn java_edition(self: &Arc<Self>) -> JavaEdition {
        JavaEdition::new(self.clone())
    }
}

fn loaders_for(loader: LoaderKind) -> Vec<String> {
    match loader {
        LoaderKind::Fabric => vec!["fabric".into()],
        LoaderKind::Quilt => vec!["quilt".into(), "fabric".into()],
        LoaderKind::NeoForge => vec!["neoforge".into()],
        LoaderKind::Forge => vec!["forge".into()],
        LoaderKind::Vanilla => Vec::new(),
    }
}

/// Version ids may contain letters, digits, `.`, `-`, `_` and `+` but never
/// path separators.
pub fn valid_version_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && !id.contains("..")
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn sanitize_component(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn parse_launch_quick_play(options: &LaunchOptions) -> Result<Option<QuickPlay>> {
    let quick_play = options.quick_play.as_deref().and_then(parse_quick_play);
    if options.quick_play.is_some() && quick_play.is_none() {
        return Err(LauncherError::InvalidInput(
            "Quick play must look like multiplayer:host:port or singleplayer:world-folder.".into(),
        ));
    }
    Ok(quick_play)
}

/// Parse `multiplayer:host:port`, `singleplayer:world` or `realms:id`.
pub fn parse_quick_play(spec: &str) -> Option<QuickPlay> {
    let (kind, rest) = spec.split_once(':')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    match kind.trim().to_ascii_lowercase().as_str() {
        "multiplayer" | "server" => Some(QuickPlay::Multiplayer(rest.to_string())),
        "singleplayer" | "world" => Some(QuickPlay::Singleplayer(rest.to_string())),
        "realms" => Some(QuickPlay::Realms(rest.to_string())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_ids_are_safe() {
        assert!(valid_version_id("1.21.1"));
        assert!(valid_version_id("fabric-loader-0.16.9-1.21.1"));
        assert!(valid_version_id("1.20.1-forge-47.3.0"));
        assert!(valid_version_id("quilt-loader-0.27.1-beta.1-1.21.1"));
        assert!(valid_version_id("1.21.5-pre1"));
        assert!(!valid_version_id("../evil"));
        assert!(!valid_version_id("a/b"));
        assert!(!valid_version_id(""));
        assert!(!valid_version_id("1.21..1"));
    }

    #[test]
    fn quick_play_parsing() {
        assert_eq!(
            parse_quick_play("multiplayer:play.example.org"),
            Some(QuickPlay::Multiplayer("play.example.org".into()))
        );
        assert_eq!(
            parse_quick_play("multiplayer:localhost:25565"),
            Some(QuickPlay::Multiplayer("localhost:25565".into()))
        );
        assert_eq!(
            parse_quick_play("singleplayer:My World"),
            Some(QuickPlay::Singleplayer("My World".into()))
        );
        assert_eq!(
            parse_quick_play("realms:12345"),
            Some(QuickPlay::Realms("12345".into()))
        );
        assert_eq!(parse_quick_play("multiplayer:"), None);
        assert_eq!(parse_quick_play("nonsense"), None);
        assert_eq!(parse_quick_play("other:x"), None);
    }

    #[test]
    fn component_sanitizing() {
        assert_eq!(sanitize_component("client-1.21.2.xml"), "client-1.21.2.xml");
        assert_eq!(sanitize_component("../evil"), ".._evil");
        assert_eq!(sanitize_component("a b/c"), "a_b_c");
    }

    #[tokio::test]
    async fn bedrock_launch_needs_no_lapis_account() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path());
        let db = Arc::new(Database::open_in_memory().unwrap());
        let launcher = Launcher::new(paths, db).unwrap();
        let mut instance = Instance::new("Bedrock test", "1.21.0");
        instance.edition = "bedrock".into();
        let instance = launcher.instances.create(instance).unwrap();
        // A cancelled token stops the launch before the game is activated, but
        // only after the Bedrock path was chosen: no account lookup happens.
        let cancel = CancellationToken::new();
        cancel.cancel();
        let console: ConsoleSink = Arc::new(|_| {});
        let err = launcher
            .launch_instance(
                &instance.id,
                "",
                LaunchOptions::default(),
                console,
                ProgressSink::noop(),
                "task-bedrock",
                cancel,
            )
            .await
            .err()
            .expect("the cancelled launch should fail");
        assert!(matches!(err, LauncherError::Cancelled));
    }
}
