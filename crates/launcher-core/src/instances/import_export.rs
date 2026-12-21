//! Export an instance to a portable zip, import that zip back, and import
//! Prism / MultiMC instance folders.

use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::archive::{extract_zip_filtered, read_zip_entry};
use crate::brand::{APP_DISPLAY_NAME, APP_VERSION};
use crate::error::{LauncherError, Result};
use crate::instances::model::{Instance, LoaderKind};
use crate::instances::store::InstanceStore;
use crate::time::now_rfc3339;

pub const EXPORT_FORMAT: &str = "lapis-instance-export";
pub const EXPORT_FORMAT_VERSION: u32 = 1;
pub const EXPORT_MANIFEST_NAME: &str = "lapis-export.json";
/// Skip single files larger than this when exporting.
pub const MAX_EXPORT_FILE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ExportOptions {
    pub worlds: bool,
    pub mods: bool,
    pub config: bool,
    pub resource_packs: bool,
    pub screenshots: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            worlds: true,
            mods: true,
            config: true,
            resource_packs: true,
            screenshots: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportManifest {
    pub format: String,
    pub format_version: u32,
    pub launcher: String,
    pub launcher_version: String,
    pub exported_at: String,
    pub instance: Instance,
    pub includes: ExportOptions,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSummary {
    pub path: PathBuf,
    pub files: usize,
    pub bytes: u64,
}

/// Decide whether a game-dir entry (relative, forward slashes) is exported.
pub fn should_include(rel: &str, opts: &ExportOptions) -> bool {
    let rel = rel.replace('\\', "/");
    let lower = rel.to_ascii_lowercase();
    if lower.starts_with("logs/")
        || lower.starts_with("crash-reports/")
        || lower.starts_with("debug/")
        || lower.starts_with(".fabric/")
        || lower.ends_with(".part")
        || lower.ends_with(".log")
        || lower.ends_with(".lock")
        || lower == "lapis-mods.json.tmp"
    {
        return false;
    }
    if lower.starts_with("mods/") {
        return opts.mods;
    }
    if lower.starts_with("saves/") {
        return opts.worlds;
    }
    if lower.starts_with("screenshots/") {
        return opts.screenshots;
    }
    if lower.starts_with("resourcepacks/") || lower.starts_with("shaderpacks/") {
        return opts.resource_packs;
    }
    if lower.starts_with("config/") || lower.starts_with("defaultconfigs/") {
        return opts.config;
    }
    // Everything else (options.txt, servers.dat, ...) is small config.
    true
}

fn collect_files(
    root: &Path,
    current: &Path,
    opts: &ExportOptions,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<()> {
    let Ok(entries) = std::fs::read_dir(current) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let ty = match entry.file_type() {
            Ok(t) => t,
            Err(_) => continue,
        };
        if ty.is_dir() {
            collect_files(root, &path, opts, out)?;
        } else if ty.is_file() {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if !should_include(&rel, opts) {
                continue;
            }
            if entry
                .metadata()
                .map(|m| m.len() > MAX_EXPORT_FILE_BYTES)
                .unwrap_or(false)
            {
                tracing::warn!(file = %rel, "skipping large file in instance export");
                continue;
            }
            out.push((rel, path));
        }
    }
    Ok(())
}

/// Export `instance` to `dest_zip`: a manifest, `instance.json` and the
/// selected files of the `minecraft/` game directory.
pub fn export_instance(
    store: &InstanceStore,
    instance: &Instance,
    dest_zip: &Path,
    opts: &ExportOptions,
) -> Result<ExportSummary> {
    let paths = store.paths();
    let game_dir = instance.game_dir(paths);
    let instance_dir = instance.dir(paths);
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    collect_files(&game_dir, &game_dir, opts, &mut files)?;

    if let Some(parent) = dest_zip.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = dest_zip.with_extension("zip.part");
    let file = File::create(&tmp)?;
    let mut zip = zip::ZipWriter::new(file);
    let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let manifest = ExportManifest {
        format: EXPORT_FORMAT.into(),
        format_version: EXPORT_FORMAT_VERSION,
        launcher: APP_DISPLAY_NAME.into(),
        launcher_version: APP_VERSION.into(),
        exported_at: now_rfc3339(),
        instance: instance.clone(),
        includes: opts.clone(),
    };
    zip.start_file(EXPORT_MANIFEST_NAME, options)
        .map_err(|e| LauncherError::Archive(e.to_string()))?;
    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    zip.write_all(manifest_json.as_bytes())?;

    let mut bytes: u64 = manifest_json.len() as u64;
    let mut count: usize = 1;

    // instance.json (portable metadata copy).
    let inst_json_path = instance_dir.join(crate::instances::store::INSTANCE_FILE);
    if let Ok(data) = std::fs::read(&inst_json_path) {
        zip.start_file("instance.json", options)
            .map_err(|e| LauncherError::Archive(e.to_string()))?;
        zip.write_all(&data)?;
        bytes += data.len() as u64;
        count += 1;
    }

    for (rel, path) in &files {
        let Ok(mut f) = File::open(path) else {
            continue;
        };
        let mut data = Vec::new();
        if f.read_to_end(&mut data).is_err() {
            continue;
        }
        let entry_name = format!("minecraft/{rel}");
        zip.start_file(entry_name, options)
            .map_err(|e| LauncherError::Archive(e.to_string()))?;
        zip.write_all(&data)?;
        bytes += data.len() as u64;
        count += 1;
    }
    zip.finish()
        .map_err(|e| LauncherError::Archive(e.to_string()))?;
    if dest_zip.exists() {
        let _ = std::fs::remove_file(dest_zip);
    }
    std::fs::rename(&tmp, dest_zip)?;
    Ok(ExportSummary {
        path: dest_zip.to_path_buf(),
        files: count,
        bytes,
    })
}

/// Make `base` unique among existing instance names by appending a counter.
pub fn unique_instance_name(store: &InstanceStore, base: &str) -> String {
    let existing: Vec<String> = store
        .list()
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.name.to_lowercase())
        .collect();
    let base = base.trim();
    let base = if base.is_empty() {
        "Imported instance"
    } else {
        base
    };
    if !existing.contains(&base.to_lowercase()) {
        return base.to_string();
    }
    for n in 2..10_000 {
        let candidate = format!("{base} ({n})");
        if !existing.contains(&candidate.to_lowercase()) {
            return candidate;
        }
    }
    format!("{base} ({})", uuid::Uuid::new_v4())
}

/// Import a zip created by [`export_instance`].
pub fn import_lapis_export(store: &InstanceStore, archive: &Path) -> Result<Instance> {
    let manifest_bytes = read_zip_entry(archive, EXPORT_MANIFEST_NAME, 4 * 1024 * 1024)?
        .ok_or_else(|| {
            LauncherError::InvalidInput(
                "This file is not a Lapis instance export (missing lapis-export.json).".into(),
            )
        })?;
    let manifest: ExportManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| LauncherError::InvalidInput(format!("Invalid export manifest: {e}")))?;
    if manifest.format != EXPORT_FORMAT {
        return Err(LauncherError::InvalidInput(
            "Unsupported export format.".into(),
        ));
    }
    if manifest.format_version > EXPORT_FORMAT_VERSION {
        return Err(LauncherError::InvalidInput(format!(
            "This export was made by a newer launcher (format version {}).",
            manifest.format_version
        )));
    }
    let mut instance = manifest.instance;
    instance.id = uuid::Uuid::new_v4().to_string();
    instance.name = unique_instance_name(store, &instance.name);
    instance.created_at = now_rfc3339();
    instance.last_played_at = None;
    instance.playtime_secs = 0;
    instance.sort_order = store.next_sort_order();
    instance.resolved_version_id = None;
    let campaign = store.create(instance.clone())?;
    let instance_dir = store.instance_dir(&campaign.id)?;

    // Only files under minecraft/ are extracted; paths are zip-slip checked.
    // Unsafe paths ("..", absolute) make extraction fail and roll back.
    let res = extract_zip_filtered(archive, &instance_dir, |name| {
        name.replace('\\', "/").starts_with("minecraft/")
    });
    if let Err(e) = res {
        // Roll back a partially imported instance.
        let _ = store.delete(&campaign.id);
        return Err(e);
    }
    store.get(&campaign.id)
}

fn parse_ini(text: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

#[derive(Deserialize)]
struct MmcPack {
    #[serde(default)]
    components: Vec<MmcComponent>,
}

#[derive(Deserialize)]
struct MmcComponent {
    uid: String,
    #[serde(default)]
    version: String,
}

fn copy_if_exists(src: &Path, dest: &Path) -> Result<()> {
    if !src.exists() {
        return Ok(());
    }
    if src.is_dir() {
        copy_tree(src, dest)?;
    } else if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
        std::fs::copy(src, dest)?;
    }
    Ok(())
}

fn copy_tree(src: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&from, &to)?;
        } else if entry.file_type()?.is_file() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

/// Import a Prism Launcher or MultiMC instance folder (best effort).
/// Reads `mmc-pack.json` for the Minecraft/loader versions and `instance.cfg`
/// for the name and memory, then copies the game directory.
pub fn import_prism_instance(store: &InstanceStore, prism_dir: &Path) -> Result<Instance> {
    let pack_path = prism_dir.join("mmc-pack.json");
    let pack_text = std::fs::read_to_string(&pack_path).map_err(|_| {
        LauncherError::InvalidInput(
            "This folder is not a Prism or MultiMC instance (mmc-pack.json not found).".into(),
        )
    })?;
    let pack: MmcPack = serde_json::from_str(&pack_text)
        .map_err(|e| LauncherError::InvalidInput(format!("Invalid mmc-pack.json: {e}")))?;
    let cfg = std::fs::read_to_string(prism_dir.join("instance.cfg"))
        .map(|t| parse_ini(&t))
        .unwrap_or_default();

    let mut mc_version = String::new();
    let mut loader = LoaderKind::Vanilla;
    let mut loader_version: Option<String> = None;
    for comp in &pack.components {
        match comp.uid.as_str() {
            "net.minecraft" => mc_version = comp.version.clone(),
            "net.fabricmc.fabric-loader" => {
                loader = LoaderKind::Fabric;
                loader_version = Some(comp.version.clone());
            }
            "org.quiltmc.quilt-loader" => {
                loader = LoaderKind::Quilt;
                loader_version = Some(comp.version.clone());
            }
            "net.neoforged" => {
                loader = LoaderKind::NeoForge;
                loader_version = Some(comp.version.trim_start_matches("neoforge-").to_string());
            }
            "net.minecraftforge" => {
                loader = LoaderKind::Forge;
                loader_version = Some(comp.version.trim_start_matches("forge-").to_string());
            }
            _ => {}
        }
    }
    if mc_version.is_empty() {
        return Err(LauncherError::InvalidInput(
            "The Prism instance does not declare a Minecraft version in mmc-pack.json.".into(),
        ));
    }
    let default_name = prism_dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "Prism instance".into());
    let name = cfg
        .get("name")
        .filter(|n| !n.trim().is_empty())
        .cloned()
        .unwrap_or(default_name);

    let mut instance = Instance::new(&unique_instance_name(store, &name), &mc_version);
    instance.loader = loader;
    instance.loader_version = loader_version;
    instance.sort_order = store.next_sort_order();
    let override_mem = cfg
        .get("OverrideMemory")
        .map(|v| v == "true")
        .unwrap_or(false);
    if override_mem {
        if let Some(mb) = cfg.get("MaxMemAlloc").and_then(|v| v.parse::<u32>().ok()) {
            if mb >= 256 {
                instance.memory_mb = mb;
            }
        }
    }
    if let Some(notes) = cfg.get("notes").filter(|n| !n.trim().is_empty()) {
        instance.notes = notes.clone();
    }

    let created = store.create(instance)?;
    let game_dest = created.game_dir(store.paths());
    // Merge all known game directories used by Prism/MultiMC layouts.
    for dir in ["minecraft", ".minecraft"] {
        copy_if_exists(&prism_dir.join(dir), &game_dest)?;
    }
    for dir in ["mods", "config", "resourcepacks", "shaderpacks", "saves"] {
        copy_if_exists(&prism_dir.join(dir), &game_dest.join(dir))?;
    }
    for file in ["options.txt", "servers.dat"] {
        copy_if_exists(&prism_dir.join(file), &game_dest.join(file))?;
    }
    store.get(&created.id)
}

/// Export helper used by the UI: suggest a file name.
pub fn suggested_export_name(instance: &Instance) -> String {
    let safe: String = instance
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = safe.trim_matches('-').to_string();
    format!(
        "{}.lapis.zip",
        if trimmed.is_empty() {
            "instance".into()
        } else {
            trimmed
        }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::paths::AppPaths;
    use std::sync::Arc;

    fn store() -> (tempfile::TempDir, InstanceStore) {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path());
        paths.ensure().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        (dir, InstanceStore::new(paths, db))
    }

    #[test]
    fn export_then_import_roundtrip() {
        let (dir, store) = store();
        let mut inst = Instance::new("My World", "1.21.1");
        inst.loader = LoaderKind::Fabric;
        inst.loader_version = Some("0.16.9".into());
        inst.memory_mb = 3072;
        let inst = store.create(inst).unwrap();
        let game = inst.game_dir(store.paths());
        std::fs::create_dir_all(game.join("mods")).unwrap();
        std::fs::create_dir_all(game.join("saves/World1")).unwrap();
        std::fs::create_dir_all(game.join("logs")).unwrap();
        std::fs::create_dir_all(game.join("screenshots")).unwrap();
        std::fs::write(game.join("options.txt"), "lang:en_us\n").unwrap();
        std::fs::write(game.join("mods/sodium.jar"), b"jar").unwrap();
        std::fs::write(game.join("saves/World1/level.dat"), b"level").unwrap();
        std::fs::write(game.join("logs/latest.log"), b"log").unwrap();
        std::fs::write(game.join("screenshots/shot.png"), b"png").unwrap();

        let zip_path = dir.path().join("export.lapis.zip");
        let opts = ExportOptions {
            screenshots: false,
            ..Default::default()
        };
        let summary = export_instance(&store, &inst, &zip_path, &opts).unwrap();
        assert_eq!(summary.files, 5); // manifest + instance.json + options + mod jar + level.dat
        assert!(zip_path.is_file());

        let imported = import_lapis_export(&store, &zip_path).unwrap();
        assert_ne!(imported.id, inst.id);
        assert_eq!(imported.name, "My World (2)");
        assert_eq!(imported.mc_version, "1.21.1");
        assert_eq!(imported.loader, LoaderKind::Fabric);
        assert_eq!(imported.memory_mb, 3072);
        let new_game = imported.game_dir(store.paths());
        assert_eq!(
            std::fs::read(new_game.join("options.txt")).unwrap(),
            b"lang:en_us\n"
        );
        assert!(new_game.join("mods/sodium.jar").is_file());
        assert!(new_game.join("saves/World1/level.dat").is_file());
        assert!(!new_game.join("logs/latest.log").exists());
        assert!(!new_game.join("screenshots/shot.png").exists());
        assert_eq!(store.list().unwrap().len(), 2);
    }

    #[test]
    fn import_rejects_non_export_zip() {
        let (dir, store) = store();
        let path = dir.path().join("random.zip");
        let file = File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file("hello.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"hi").unwrap();
        zip.finish().unwrap();
        let err = import_lapis_export(&store, &path).unwrap_err();
        assert!(matches!(err, LauncherError::InvalidInput(_)));
    }

    #[test]
    fn import_zip_slip_is_blocked() {
        let (dir, store) = store();
        let path = dir.path().join("evil.zip");
        let manifest = ExportManifest {
            format: EXPORT_FORMAT.into(),
            format_version: 1,
            launcher: "Lapis Launcher".into(),
            launcher_version: "0.1.0".into(),
            exported_at: now_rfc3339(),
            instance: Instance::new("Evil", "1.21"),
            includes: ExportOptions::default(),
        };
        let file = File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        zip.start_file(
            EXPORT_MANIFEST_NAME,
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(serde_json::to_string(&manifest).unwrap().as_bytes())
            .unwrap();
        zip.start_file(
            "minecraft/../../escaped.txt",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
        zip.write_all(b"boom").unwrap();
        zip.finish().unwrap();
        let res = import_lapis_export(&store, &path);
        assert!(res.is_err());
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn import_prism_folder() {
        let (dir, store) = store();
        let prism = dir.path().join("prism-instance");
        std::fs::create_dir_all(prism.join("minecraft/mods")).unwrap();
        std::fs::create_dir_all(prism.join("minecraft/saves")).unwrap();
        std::fs::write(prism.join("minecraft/mods/lithium.jar"), b"jar").unwrap();
        std::fs::write(
            prism.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.9"}]}"#,
        )
        .unwrap();
        std::fs::write(
            prism.join("instance.cfg"),
            "name=Fabric Fun\nOverrideMemory=true\nMaxMemAlloc=3072\n",
        )
        .unwrap();
        let inst = import_prism_instance(&store, &prism).unwrap();
        assert_eq!(inst.name, "Fabric Fun");
        assert_eq!(inst.mc_version, "1.21.1");
        assert_eq!(inst.loader, LoaderKind::Fabric);
        assert_eq!(inst.loader_version.as_deref(), Some("0.16.9"));
        assert_eq!(inst.memory_mb, 3072);
        assert!(inst
            .game_dir(store.paths())
            .join("mods/lithium.jar")
            .is_file());
    }

    #[test]
    fn prism_import_needs_mmc_pack() {
        let (dir, store) = store();
        let empty = dir.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert!(import_prism_instance(&store, &empty).is_err());
    }

    #[test]
    fn suggested_names_are_safe() {
        let mut inst = Instance::new("My Cool: World!", "1.21");
        inst.name = "My Cool: World!".into();
        assert_eq!(suggested_export_name(&inst), "My-Cool--World.lapis.zip");
    }
}
