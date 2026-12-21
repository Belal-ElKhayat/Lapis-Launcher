//! Installing mods and `.mrpack` modpacks from Modrinth, plus the per-instance
//! mod index (`mods/lapis-mods.json`) used by the Mods tab.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::archive::read_zip_entry;
use crate::download::progress::ProgressSink;
use crate::download::queue::{DownloadItem, DownloadOptions, DownloadQueue};
use crate::error::{LauncherError, Result};
use crate::instances::import_export::unique_instance_name;
use crate::instances::model::{Instance, LoaderKind};
use crate::instances::store::InstanceStore;
use crate::modrinth::client::ModrinthClient;
use crate::modrinth::models::Version;
use crate::paths::safe_join;
use crate::time::now_rfc3339;

pub const MOD_INDEX_FILE: &str = "lapis-mods.json";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    /// Canonical enabled file name, e.g. `sodium-fabric-0.6.0.jar`.
    pub filename: String,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    pub name: String,
    pub version_number: Option<String>,
    /// SHA-1 of the enabled file, when known.
    pub sha1: Option<String>,
    pub enabled: bool,
    /// "modrinth" or "manual".
    pub source: String,
    pub installed_at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModIndex {
    pub mods: Vec<InstalledMod>,
}

type IndexMap = HashMap<String, InstalledMod>;

/// Manages the `mods/` folder of one instance.
pub struct ModManager {
    game_dir: PathBuf,
}

fn split_mod_filename(file_name: &str) -> Option<(String, bool)> {
    if file_name.contains('/') || file_name.contains('\\') || file_name.contains("..") {
        return None;
    }
    if let Some(base) = file_name.strip_suffix(".jar.disabled") {
        return Some((format!("{base}.jar"), false));
    }
    if file_name.ends_with(".jar") {
        return Some((file_name.to_string(), true));
    }
    None
}

fn pretty_mod_name(filename: &str) -> String {
    let stem = filename.strip_suffix(".jar").unwrap_or(filename);
    stem.replace(['-', '_'], " ")
}

impl ModManager {
    pub fn new(game_dir: impl Into<PathBuf>) -> Self {
        Self {
            game_dir: game_dir.into(),
        }
    }

    pub fn mods_dir(&self) -> PathBuf {
        self.game_dir.join("mods")
    }

    pub fn index_path(&self) -> PathBuf {
        self.mods_dir().join(MOD_INDEX_FILE)
    }

    fn load_map(&self) -> IndexMap {
        std::fs::read_to_string(self.index_path())
            .ok()
            .and_then(|t| serde_json::from_str::<ModIndex>(&t).ok())
            .map(|idx| {
                idx.mods
                    .into_iter()
                    .map(|m| (m.filename.to_lowercase(), m))
                    .collect()
            })
            .unwrap_or_default()
    }

    fn save_map(&self, map: &IndexMap) -> Result<()> {
        std::fs::create_dir_all(self.mods_dir())?;
        let mut mods: Vec<InstalledMod> = map.values().cloned().collect();
        mods.sort_by_key(|a| a.name.to_lowercase());
        let json = serde_json::to_string_pretty(&ModIndex { mods })?;
        let tmp = self.index_path().with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        let target = self.index_path();
        if target.exists() {
            let _ = std::fs::remove_file(&target);
        }
        std::fs::rename(&tmp, &target)?;
        Ok(())
    }

    /// Mods on disk, merged with metadata from the index.
    pub fn list(&self) -> Vec<InstalledMod> {
        let mut map = self.load_map();
        let mut out = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        if let Ok(entries) = std::fs::read_dir(self.mods_dir()) {
            for entry in entries.flatten() {
                let file_name = entry.file_name().to_string_lossy().to_string();
                let Some((base, enabled)) = split_mod_filename(&file_name) else {
                    continue;
                };
                if !entry.path().is_file() {
                    continue;
                }
                let key = base.to_lowercase();
                let mut meta = map.remove(&key).unwrap_or_else(|| InstalledMod {
                    filename: base.clone(),
                    project_id: None,
                    version_id: None,
                    name: pretty_mod_name(&base),
                    version_number: None,
                    sha1: None,
                    enabled,
                    source: "manual".into(),
                    installed_at: now_rfc3339(),
                });
                meta.filename = base;
                meta.enabled = enabled;
                seen.insert(key);
                out.push(meta);
            }
        }
        out.sort_by_key(|a| a.name.to_lowercase());
        out
    }

    /// Enable or disable a mod by renaming `.jar` ↔ `.jar.disabled`.
    pub fn set_enabled(&self, filename: &str, enabled: bool) -> Result<InstalledMod> {
        let (base, currently_enabled) = split_mod_filename(filename)
            .ok_or_else(|| LauncherError::InvalidInput("invalid mod file name".into()))?;
        let enabled_path = self.mods_dir().join(&base);
        let disabled_path = self.mods_dir().join(format!("{base}.disabled"));
        if enabled != currently_enabled || (!enabled_path.exists() && !disabled_path.exists()) {
            if enabled {
                if !disabled_path.is_file() {
                    return Err(LauncherError::NotFound(format!("mod {base}")));
                }
                std::fs::rename(&disabled_path, &enabled_path)?;
            } else {
                if !enabled_path.is_file() {
                    return Err(LauncherError::NotFound(format!("mod {base}")));
                }
                std::fs::rename(&enabled_path, &disabled_path)?;
            }
        }
        let mut map = self.load_map();
        let mut entry = map
            .remove(&base.to_lowercase())
            .unwrap_or_else(|| InstalledMod {
                filename: base.clone(),
                project_id: None,
                version_id: None,
                name: pretty_mod_name(&base),
                version_number: None,
                sha1: None,
                enabled,
                source: "manual".into(),
                installed_at: now_rfc3339(),
            });
        entry.filename = base.clone();
        entry.enabled = enabled;
        map.insert(base.to_lowercase(), entry.clone());
        self.save_map(&map)?;
        Ok(entry)
    }

    /// Remove a mod file (enabled or disabled) and its index entry.
    pub fn remove(&self, filename: &str) -> Result<()> {
        let (base, _) = split_mod_filename(filename)
            .ok_or_else(|| LauncherError::InvalidInput("invalid mod file name".into()))?;
        let enabled_path = self.mods_dir().join(&base);
        let disabled_path = self.mods_dir().join(format!("{base}.disabled"));
        let mut removed = false;
        for p in [&enabled_path, &disabled_path] {
            if p.is_file() {
                std::fs::remove_file(p)?;
                removed = true;
            }
        }
        if !removed {
            return Err(LauncherError::NotFound(format!("mod {base}")));
        }
        let mut map = self.load_map();
        map.remove(&base.to_lowercase());
        self.save_map(&map)?;
        Ok(())
    }

    /// Insert or replace metadata for a mod file.
    pub fn upsert(&self, entry: InstalledMod) -> Result<()> {
        let mut map = self.load_map();
        map.insert(entry.filename.to_lowercase(), entry);
        self.save_map(&map)
    }
}

fn loader_filter(loader: LoaderKind) -> Vec<String> {
    match loader {
        LoaderKind::Fabric => vec!["fabric".into()],
        LoaderKind::Quilt => vec!["quilt".into(), "fabric".into()],
        LoaderKind::NeoForge => vec!["neoforge".into()],
        LoaderKind::Forge => vec!["forge".into()],
        LoaderKind::Vanilla => Vec::new(),
    }
}

/// Preferred Modrinth loader names for a loader kind.
pub fn modrinth_loaders(loader: LoaderKind) -> Vec<String> {
    loader_filter(loader)
}

fn sanitize_download_filename(name: &str) -> Result<String> {
    let base = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    if base.is_empty() || base == "." || base == ".." || base.contains("..") {
        return Err(LauncherError::InvalidInput(format!(
            "Modrinth returned an unsafe file name: {name}"
        )));
    }
    Ok(base)
}

#[derive(Clone, Debug)]
pub struct ModInstallRequest {
    pub project_id: String,
    /// Specific version id; `None` picks the newest compatible version.
    pub version_id: Option<String>,
    pub game_version: String,
    pub loader: LoaderKind,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallResult {
    pub installed: Vec<InstalledMod>,
    pub already_present: Vec<String>,
}

/// Pick the newest version of a project matching the loader and game version.
pub async fn resolve_version(
    client: &ModrinthClient,
    project_id: &str,
    version_id: Option<&str>,
    game_version: &str,
    loader: LoaderKind,
) -> Result<Version> {
    if loader == LoaderKind::Vanilla {
        return Err(LauncherError::InvalidInput(
            "This instance has no mod loader. Install Fabric, Quilt, NeoForge or Forge first."
                .into(),
        ));
    }
    if let Some(vid) = version_id {
        return client.version(vid).await;
    }
    let loaders = loader_filter(loader);
    // Forge and NeoForge are distinct on Modrinth; try the primary loader
    // first and then the fallbacks (Quilt also accepts Fabric mods).
    let mut versions = client
        .project_versions(project_id, &loaders[..1], &[game_version.to_string()])
        .await?;
    if versions.is_empty() && loaders.len() > 1 {
        versions = client
            .project_versions(project_id, &loaders[1..], &[game_version.to_string()])
            .await?;
    }
    versions.into_iter().next().ok_or_else(|| {
        LauncherError::NotFound(format!(
            "No version of {project_id} is available for Minecraft {game_version} on {}.",
            loader.display_name()
        ))
    })
}

/// Install a mod and its required dependencies into an instance.
///
/// Files are verified (SHA-1 + SHA-512) before they are moved into `mods/`.
pub async fn install_mod(
    client: &ModrinthClient,
    queue: &DownloadQueue,
    game_dir: &Path,
    req: &ModInstallRequest,
    progress: ProgressSink,
    task_id: &str,
    cancel: CancellationToken,
) -> Result<ModInstallResult> {
    let manager = ModManager::new(game_dir);
    let existing = manager.load_map();

    let mut queue_projects: VecDeque<(String, Option<String>)> = VecDeque::new();
    queue_projects.push_back((req.project_id.clone(), req.version_id.clone()));
    let mut visited: HashSet<String> = HashSet::new();
    let mut items: Vec<DownloadItem> = Vec::new();
    let mut pending: Vec<InstalledMod> = Vec::new();
    let mut result = ModInstallResult::default();
    let mut total_label = req.project_id.clone();

    while let Some((project_id, version_id)) = queue_projects.pop_front() {
        if !visited.insert(project_id.to_lowercase()) {
            continue;
        }
        let version = resolve_version(
            client,
            &project_id,
            version_id.as_deref(),
            &req.game_version,
            req.loader,
        )
        .await?;
        let file = version.primary_file().cloned().ok_or_else(|| {
            LauncherError::NotFound(format!(
                "The selected version of {project_id} has no downloadable file."
            ))
        })?;
        let filename = sanitize_download_filename(&file.filename)?;
        let dest = manager.mods_dir().join(&filename);

        let already = existing
            .get(&filename.to_lowercase())
            .map(|m| {
                (m.version_id.as_deref() == Some(version.id.as_str()))
                    || (!file.hashes.sha1.is_empty()
                        && m.sha1.as_deref() == Some(file.hashes.sha1.as_str()))
            })
            .unwrap_or(false)
            && (dest.is_file()
                || manager
                    .mods_dir()
                    .join(format!("{filename}.disabled"))
                    .is_file());

        if already {
            result.already_present.push(filename);
        } else {
            items.push(
                DownloadItem::new(file.url.clone(), dest)
                    .sha1(file.hashes.sha1.clone())
                    .sha512(file.hashes.sha512.clone())
                    .size(if file.size > 0 { Some(file.size) } else { None })
                    .label(filename.clone()),
            );
            pending.push(InstalledMod {
                filename,
                project_id: Some(version.project_id.clone()),
                version_id: Some(version.id.clone()),
                name: version.name.clone(),
                version_number: Some(version.version_number.clone()),
                sha1: Some(file.hashes.sha1.clone()),
                enabled: true,
                source: "modrinth".into(),
                installed_at: now_rfc3339(),
            });
        }

        for dep in &version.dependencies {
            if dep.dependency_type != "required" {
                continue;
            }
            let Some(dep_project) = &dep.project_id else {
                continue;
            };
            if visited.contains(&dep_project.to_lowercase()) {
                continue;
            }
            queue_projects.push_back((dep_project.clone(), dep.version_id.clone()));
        }
    }

    if items.is_empty() {
        return Ok(result);
    }
    total_label = format!(
        "Installing {}",
        pending
            .first()
            .map(|m| m.name.clone())
            .unwrap_or(total_label)
    );
    std::fs::create_dir_all(manager.mods_dir())?;
    queue
        .run(
            items,
            DownloadOptions::default(),
            progress,
            task_id,
            &total_label,
            cancel,
        )
        .await?;
    for entry in pending {
        manager.upsert(entry.clone())?;
        result.installed.push(entry);
    }
    Ok(result)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModUpdate {
    pub filename: String,
    pub project_id: String,
    pub name: String,
    pub current_version_id: Option<String>,
    pub latest_version_id: String,
    pub latest_version_number: String,
    pub latest_filename: String,
    pub changelog: Option<String>,
}

/// Check installed Modrinth mods for newer compatible versions.
pub async fn check_updates(
    client: &ModrinthClient,
    game_dir: &Path,
    loader: LoaderKind,
    game_version: &str,
) -> Result<Vec<ModUpdate>> {
    let manager = ModManager::new(game_dir);
    let mods = manager.list();
    let mut updates = Vec::new();
    for m in mods {
        let (Some(project_id), Some(current_version)) = (&m.project_id, &m.version_id) else {
            continue;
        };
        let Ok(versions) = resolve_version(client, project_id, None, game_version, loader).await
        else {
            continue;
        };
        if &versions.id == current_version {
            continue;
        }
        let Some(file) = versions.primary_file() else {
            continue;
        };
        updates.push(ModUpdate {
            filename: m.filename.clone(),
            project_id: project_id.clone(),
            name: m.name.clone(),
            current_version_id: Some(current_version.clone()),
            latest_version_id: versions.id.clone(),
            latest_version_number: versions.version_number.clone(),
            latest_filename: file.filename.clone(),
            changelog: versions.changelog.clone(),
        });
    }
    Ok(updates)
}

// ---------------------------------------------------------------------------
// .mrpack modpacks
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackFile {
    pub path: String,
    #[serde(default)]
    pub hashes: crate::modrinth::models::VersionHashes,
    #[serde(default)]
    pub downloads: Vec<String>,
    #[serde(default)]
    pub file_size: Option<u64>,
    #[serde(default)]
    pub env: Option<MrpackEnv>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackEnv {
    #[serde(default)]
    pub client: Option<String>,
    #[serde(default)]
    pub server: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MrpackIndex {
    pub format_version: u32,
    #[serde(default)]
    pub game: String,
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub files: Vec<MrpackFile>,
    #[serde(default)]
    pub dependencies: HashMap<String, String>,
}

/// Paths a `.mrpack` is allowed to write into the game directory.
pub fn mrpack_path_allowed(path: &str) -> bool {
    let p = path.replace('\\', "/");
    if p.starts_with('/') || p.contains(':') || p.contains("..") {
        return false;
    }
    let mut parts = p.split('/');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || parts.any(|s| s.is_empty()) {
        return false;
    }
    matches!(
        first,
        "mods"
            | "config"
            | "defaultconfigs"
            | "resourcepacks"
            | "shaderpacks"
            | "kubejs"
            | "scripts"
            | "patchouli_books"
            | "datapacks"
            | "options.txt"
            | "optionsof.txt"
            | "optionsshaders.txt"
            | "servers.dat"
            | "servers.dat_old"
    )
}

/// Map `.mrpack` dependency keys to (Minecraft version, loader, loader version).
pub fn mrpack_loader(index: &MrpackIndex) -> Result<(String, LoaderKind, Option<String>)> {
    let mc = index
        .dependencies
        .get("minecraft")
        .cloned()
        .ok_or_else(|| {
            LauncherError::InvalidInput("The modpack does not declare a Minecraft version.".into())
        })?;
    let loader = if let Some(v) = index.dependencies.get("fabric-loader") {
        (LoaderKind::Fabric, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("quilt-loader") {
        (LoaderKind::Quilt, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("neoforge") {
        (LoaderKind::NeoForge, Some(v.clone()))
    } else if let Some(v) = index.dependencies.get("forge") {
        (LoaderKind::Forge, Some(v.clone()))
    } else {
        (LoaderKind::Vanilla, None)
    };
    Ok((mc, loader.0, loader.1))
}

/// Install a Modrinth modpack (`.mrpack`) as a new instance.
pub async fn install_mrpack(
    client: &ModrinthClient,
    queue: &DownloadQueue,
    store: &InstanceStore,
    archive: &Path,
    progress: ProgressSink,
    task_id: &str,
    cancel: CancellationToken,
) -> Result<Instance> {
    let _ = client; // modpack files come from the URLs in the index
    let index_bytes = read_zip_entry(archive, "modrinth.index.json", 16 * 1024 * 1024)?
        .ok_or_else(|| {
            LauncherError::InvalidInput(
                "This file is not a Modrinth modpack (missing modrinth.index.json).".into(),
            )
        })?;
    let index: MrpackIndex = serde_json::from_slice(&index_bytes)
        .map_err(|e| LauncherError::InvalidInput(format!("Invalid modrinth.index.json: {e}")))?;
    if index.format_version != 1 {
        return Err(LauncherError::InvalidInput(format!(
            "Unsupported modpack format version {}.",
            index.format_version
        )));
    }
    let (mc_version, loader, loader_version) = mrpack_loader(&index)?;

    let name = if index.name.trim().is_empty() {
        archive
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Modpack".into())
    } else {
        index.name.clone()
    };
    let mut instance = Instance::new(&unique_instance_name(store, &name), &mc_version);
    instance.loader = loader;
    instance.loader_version = loader_version;
    instance.sort_order = store.next_sort_order();
    let instance = store.create(instance)?;
    let game_dir = instance.game_dir(store.paths());

    // Download the listed files into the game directory.
    let mut items = Vec::new();
    for file in &index.files {
        if file
            .env
            .as_ref()
            .and_then(|e| e.client.as_deref())
            .map(|c| c.eq_ignore_ascii_case("unsupported"))
            .unwrap_or(false)
        {
            continue;
        }
        if !mrpack_path_allowed(&file.path) {
            let _ = store.delete(&instance.id);
            return Err(LauncherError::InvalidInput(format!(
                "The modpack tries to write outside the allowed folders: {}",
                file.path
            )));
        }
        let Some(url) = file.downloads.first() else {
            continue;
        };
        let dest = safe_join(&game_dir, &file.path)?;
        items.push(
            DownloadItem::new(url.clone(), dest)
                .sha1(file.hashes.sha1.clone())
                .sha512(file.hashes.sha512.clone())
                .size(file.file_size)
                .label(file.path.clone()),
        );
    }

    let res: Result<()> = async {
        if !items.is_empty() {
            queue
                .run(
                    items,
                    DownloadOptions::default(),
                    progress,
                    task_id,
                    &format!("Installing {name}"),
                    cancel.clone(),
                )
                .await?;
        }
        // Extract overrides/client-overrides off the async runtime.
        let archive = archive.to_path_buf();
        let game_dir = game_dir.clone();
        tokio::task::spawn_blocking(move || extract_mrpack_overrides(&archive, &game_dir))
            .await
            .map_err(|e| LauncherError::Other(format!("modpack extraction failed: {e}")))??;
        Ok(())
    }
    .await;
    if let Err(e) = res {
        let _ = store.delete(&instance.id);
        return Err(e);
    }
    store.get(&instance.id)
}

fn extract_mrpack_overrides(archive: &Path, game_dir: &Path) -> Result<usize> {
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| LauncherError::Archive(format!("invalid zip: {e}")))?;
    std::fs::create_dir_all(game_dir)?;
    let mut count = 0;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| LauncherError::Archive(format!("zip entry error: {e}")))?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        let rest = name
            .strip_prefix("overrides/")
            .or_else(|| name.strip_prefix("client-overrides/"));
        let Some(rest) = rest else {
            continue;
        };
        if rest.is_empty() || !mrpack_path_allowed(rest) {
            continue;
        }
        let target = match safe_join(game_dir, rest) {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!(entry = %name, error = %e, "skipping unsafe override");
                continue;
            }
        };
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&target)?;
        std::io::copy(&mut entry, &mut out)?;
        count += 1;
    }
    Ok(count)
}

#[allow(dead_code)]
fn _read_unused(_: &mut dyn Read) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_mods() -> (tempfile::TempDir, ModManager) {
        let dir = tempfile::tempdir().unwrap();
        let manager = ModManager::new(dir.path());
        std::fs::create_dir_all(manager.mods_dir()).unwrap();
        (dir, manager)
    }

    #[test]
    fn split_filenames() {
        assert_eq!(split_mod_filename("a.jar"), Some(("a.jar".into(), true)));
        assert_eq!(
            split_mod_filename("a.jar.disabled"),
            Some(("a.jar".into(), false))
        );
        assert_eq!(split_mod_filename("a.txt"), None);
        assert_eq!(split_mod_filename("../a.jar"), None);
        assert_eq!(split_mod_filename("dir/a.jar"), None);
    }

    #[test]
    fn enable_disable_remove_roundtrip() {
        let (_dir, manager) = temp_mods();
        std::fs::write(manager.mods_dir().join("sodium.jar"), b"jar").unwrap();
        std::fs::write(manager.mods_dir().join("lithium.jar.disabled"), b"jar2").unwrap();
        let listed = manager.list();
        assert_eq!(listed.len(), 2);
        let sodium = listed.iter().find(|m| m.filename == "sodium.jar").unwrap();
        assert!(sodium.enabled);
        assert_eq!(sodium.source, "manual");
        let lithium = listed.iter().find(|m| m.filename == "lithium.jar").unwrap();
        assert!(!lithium.enabled);

        manager.set_enabled("sodium.jar", false).unwrap();
        assert!(manager.mods_dir().join("sodium.jar.disabled").is_file());
        assert!(!manager.mods_dir().join("sodium.jar").exists());
        assert!(
            !manager
                .list()
                .iter()
                .find(|m| m.filename == "sodium.jar")
                .unwrap()
                .enabled
        );

        manager.set_enabled("sodium.jar.disabled", true).unwrap();
        assert!(manager.mods_dir().join("sodium.jar").is_file());

        manager.remove("lithium.jar").unwrap();
        assert!(!manager.mods_dir().join("lithium.jar.disabled").exists());
        assert_eq!(manager.list().len(), 1);
        assert!(manager.remove("missing.jar").is_err());
    }

    #[test]
    fn index_metadata_is_kept_and_sorted() {
        let (_dir, manager) = temp_mods();
        std::fs::write(manager.mods_dir().join("sodium.jar"), b"jar").unwrap();
        manager
            .upsert(InstalledMod {
                filename: "sodium.jar".into(),
                project_id: Some("AANobbMI".into()),
                version_id: Some("v1".into()),
                name: "Sodium".into(),
                version_number: Some("0.6.0".into()),
                sha1: Some("abc".into()),
                enabled: true,
                source: "modrinth".into(),
                installed_at: now_rfc3339(),
            })
            .unwrap();
        let listed = manager.list();
        assert_eq!(listed[0].project_id.as_deref(), Some("AANobbMI"));
        assert_eq!(listed[0].name, "Sodium");
        let raw = std::fs::read_to_string(manager.index_path()).unwrap();
        assert!(raw.contains("lapis") || raw.contains("mods"));
        assert!(raw.contains("AANobbMI"));
    }

    #[test]
    fn mrpack_paths() {
        assert!(mrpack_path_allowed("mods/sodium.jar"));
        assert!(mrpack_path_allowed("config/sodium-options.json"));
        assert!(mrpack_path_allowed("options.txt"));
        assert!(!mrpack_path_allowed("../evil.txt"));
        assert!(!mrpack_path_allowed("mods/../../evil.jar"));
        assert!(!mrpack_path_allowed("/abs/path.jar"));
        assert!(!mrpack_path_allowed("C:/evil.jar"));
        assert!(!mrpack_path_allowed("logs/latest.log"));
        assert!(!mrpack_path_allowed("mods//a.jar"));
    }

    #[test]
    fn mrpack_index_parsing() {
        let json = r#"{
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "abc",
            "name": "Fabulously Optimized",
            "files": [
                {"path":"mods/sodium.jar","hashes":{"sha1":"aa","sha512":"bb"},"downloads":["https://cdn.modrinth.com/x.jar"],"fileSize":123,"env":{"client":"required","server":"unsupported"}},
                {"path":"mods/server-only.jar","hashes":{"sha1":"cc","sha512":"dd"},"downloads":["https://cdn.modrinth.com/y.jar"],"env":{"client":"unsupported","server":"required"}}
            ],
            "dependencies": {"minecraft":"1.21.1","fabric-loader":"0.16.9"}
        }"#;
        let idx: MrpackIndex = serde_json::from_str(json).unwrap();
        assert_eq!(idx.files.len(), 2);
        let (mc, loader, ver) = mrpack_loader(&idx).unwrap();
        assert_eq!(mc, "1.21.1");
        assert_eq!(loader, LoaderKind::Fabric);
        assert_eq!(ver.as_deref(), Some("0.16.9"));
        assert_eq!(
            idx.files[0].env.as_ref().unwrap().client.as_deref(),
            Some("required")
        );
    }

    #[test]
    fn mrpack_loader_variants() {
        let mut idx: MrpackIndex = serde_json::from_str(
            r#"{"formatVersion":1,"dependencies":{"minecraft":"1.20.1","forge":"47.3.0"}}"#,
        )
        .unwrap();
        assert_eq!(mrpack_loader(&idx).unwrap().1, LoaderKind::Forge);
        idx.dependencies.remove("forge");
        idx.dependencies
            .insert("neoforge".into(), "20.4.237".into());
        assert_eq!(mrpack_loader(&idx).unwrap().1, LoaderKind::NeoForge);
        idx.dependencies.remove("neoforge");
        assert_eq!(mrpack_loader(&idx).unwrap().1, LoaderKind::Vanilla);
        let empty: MrpackIndex =
            serde_json::from_str(r#"{"formatVersion":1,"dependencies":{}}"#).unwrap();
        assert!(mrpack_loader(&empty).is_err());
    }

    #[test]
    fn loader_filters() {
        assert_eq!(loader_filter(LoaderKind::Fabric), vec!["fabric"]);
        assert_eq!(loader_filter(LoaderKind::Quilt), vec!["quilt", "fabric"]);
        assert_eq!(loader_filter(LoaderKind::NeoForge), vec!["neoforge"]);
        assert_eq!(loader_filter(LoaderKind::Forge), vec!["forge"]);
        assert!(loader_filter(LoaderKind::Vanilla).is_empty());
    }
}
