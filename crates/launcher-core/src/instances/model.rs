//! Instance model. An instance is a folder with `instance.json` plus a
//! `minecraft/` game directory. Shared assets, libraries and versions live in
//! a global cache.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::launch::args::Resolution;
use crate::paths::AppPaths;
use crate::time::now_rfc3339;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    #[default]
    Vanilla,
    Fabric,
    Quilt,
    #[serde(rename = "neoforge")]
    NeoForge,
    Forge,
}

impl LoaderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LoaderKind::Vanilla => "vanilla",
            LoaderKind::Fabric => "fabric",
            LoaderKind::Quilt => "quilt",
            LoaderKind::NeoForge => "neoforge",
            LoaderKind::Forge => "forge",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "vanilla" | "none" | "" => Some(LoaderKind::Vanilla),
            "fabric" => Some(LoaderKind::Fabric),
            "quilt" => Some(LoaderKind::Quilt),
            "neoforge" => Some(LoaderKind::NeoForge),
            "forge" => Some(LoaderKind::Forge),
            _ => None,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            LoaderKind::Vanilla => "Vanilla",
            LoaderKind::Fabric => "Fabric",
            LoaderKind::Quilt => "Quilt",
            LoaderKind::NeoForge => "NeoForge",
            LoaderKind::Forge => "Forge",
        }
    }

    /// True when the loader supports Modrinth mods directly (`mods/` folder).
    pub fn supports_mods(self) -> bool {
        !matches!(self, LoaderKind::Vanilla)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    /// Emoji or short string shown as the instance icon.
    pub icon: Option<String>,
    /// Accent color override (hex, e.g. "#3b82f6").
    pub accent: Option<String>,
    /// Edition id: "java" for now.
    pub edition: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    pub java_path: Option<String>,
    pub java_major: Option<u32>,
    pub memory_mb: u32,
    pub min_memory_mb: Option<u32>,
    /// JVM preset id: balanced | low-memory | performance.
    pub jvm_preset: String,
    pub jvm_args: Vec<String>,
    pub resolution: Option<Resolution>,
    pub fullscreen: bool,
    pub created_at: String,
    pub last_played_at: Option<String>,
    pub playtime_secs: u64,
    pub notes: String,
    pub tags: Vec<String>,
    pub favorite: bool,
    pub group: Option<String>,
    pub sort_order: i64,
    /// Full version id that was last installed for this instance
    /// (e.g. `fabric-loader-0.16.9-1.21.1`). `None` means `mc_version`.
    pub resolved_version_id: Option<String>,
}

impl Default for Instance {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            icon: None,
            accent: None,
            edition: "java".into(),
            mc_version: String::new(),
            loader: LoaderKind::Vanilla,
            loader_version: None,
            java_path: None,
            java_major: None,
            memory_mb: 4096,
            min_memory_mb: None,
            jvm_preset: "balanced".into(),
            jvm_args: Vec::new(),
            resolution: None,
            fullscreen: false,
            created_at: String::new(),
            last_played_at: None,
            playtime_secs: 0,
            notes: String::new(),
            tags: Vec::new(),
            favorite: false,
            group: None,
            sort_order: 0,
            resolved_version_id: None,
        }
    }
}

impl Instance {
    pub fn new(name: &str, mc_version: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.trim().to_string(),
            mc_version: mc_version.to_string(),
            created_at: now_rfc3339(),
            ..Default::default()
        }
    }

    /// Instance folder: `<data>/instances/<id>`.
    pub fn dir(&self, paths: &AppPaths) -> PathBuf {
        paths.instances_dir().join(&self.id)
    }

    /// Game directory: `<instance>/minecraft`.
    pub fn game_dir(&self, paths: &AppPaths) -> PathBuf {
        self.dir(paths).join("minecraft")
    }

    pub fn mods_dir(&self, paths: &AppPaths) -> PathBuf {
        self.game_dir(paths).join("mods")
    }

    /// The version id whose JSON should be resolved and launched.
    pub fn version_id(&self) -> String {
        self.resolved_version_id
            .clone()
            .unwrap_or_else(|| self.mc_version.clone())
    }

    /// Validate fields that are used to build file system paths.
    pub fn sanitize(mut self) -> Self {
        self.name = self.name.trim().to_string();
        if self.name.is_empty() {
            self.name = "Unnamed instance".into();
        }
        if self.edition.trim().is_empty() {
            self.edition = "java".into();
        }
        if self.jvm_preset.trim().is_empty() {
            self.jvm_preset = "balanced".into();
        }
        self.memory_mb = self.memory_mb.clamp(256, 65_536);
        if let Some(min) = self.min_memory_mb {
            self.min_memory_mb = Some(min.clamp(128, self.memory_mb));
        }
        if let Some(accent) = &self.accent {
            let valid = accent.len() == 7
                && accent.starts_with('#')
                && accent[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !valid {
                self.accent = None;
            }
        }
        if let Some(r) = self.resolution {
            if r.width < 320 || r.height < 240 || r.width > 16_384 || r.height > 16_384 {
                self.resolution = None;
            }
        }
        self.group = self.group.take().filter(|g| !g.trim().is_empty());
        self
    }

    /// True when the id is safe to use as a folder name.
    pub fn is_valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 64
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_instance_defaults() {
        let inst = Instance::new("  My World  ", "1.21.1");
        assert_eq!(inst.name, "My World");
        assert_eq!(inst.edition, "java");
        assert_eq!(inst.loader, LoaderKind::Vanilla);
        assert!(Instance::is_valid_id(&inst.id));
        assert_eq!(inst.version_id(), "1.21.1");
        assert!(!inst.created_at.is_empty());
    }

    #[test]
    fn roundtrip_json_and_camel_case() {
        let mut inst = Instance::new("Test", "1.20.4");
        inst.loader = LoaderKind::NeoForge;
        inst.loader_version = Some("20.4.237".into());
        inst.resolution = Some(Resolution {
            width: 1920,
            height: 1080,
        });
        inst.tags = vec!["survival".into()];
        let json = serde_json::to_string_pretty(&inst).unwrap();
        assert!(json.contains("\"mcVersion\": \"1.20.4\""));
        assert!(json.contains("\"loader\": \"neoforge\""));
        assert!(json.contains("\"memoryMb\": 4096"));
        let back: Instance = serde_json::from_str(&json).unwrap();
        assert_eq!(inst, back);
    }

    #[test]
    fn unknown_fields_use_defaults() {
        let inst: Instance =
            serde_json::from_str(r#"{"id":"abc","name":"Old","mcVersion":"1.19.4"}"#).unwrap();
        assert_eq!(inst.edition, "java");
        assert_eq!(inst.memory_mb, 4096);
        assert_eq!(inst.jvm_preset, "balanced");
        assert!(!inst.favorite);
        assert_eq!(inst.loader, LoaderKind::Vanilla);
    }

    #[test]
    fn loader_kinds() {
        assert_eq!(LoaderKind::parse("Fabric"), Some(LoaderKind::Fabric));
        assert_eq!(LoaderKind::parse("neoforge"), Some(LoaderKind::NeoForge));
        assert_eq!(LoaderKind::parse("quilt"), Some(LoaderKind::Quilt));
        assert_eq!(LoaderKind::parse("forge"), Some(LoaderKind::Forge));
        assert_eq!(LoaderKind::parse("nope"), None);
        assert_eq!(LoaderKind::Forge.as_str(), "forge");
        assert!(LoaderKind::Fabric.supports_mods());
        assert!(!LoaderKind::Vanilla.supports_mods());
        let json = serde_json::to_string(&LoaderKind::NeoForge).unwrap();
        assert_eq!(json, "\"neoforge\"");
    }

    #[test]
    fn sanitize_clamps_values() {
        let mut inst = Instance::new("  ", "1.21");
        inst.memory_mb = 50;
        inst.accent = Some("blue".into());
        inst.resolution = Some(Resolution {
            width: 100,
            height: 100,
        });
        let inst = inst.sanitize();
        assert_eq!(inst.name, "Unnamed instance");
        assert_eq!(inst.memory_mb, 256);
        assert_eq!(inst.accent, None);
        assert_eq!(inst.resolution, None);
    }

    #[test]
    fn ids_are_validated() {
        assert!(Instance::is_valid_id(
            "3f1c2a4e-1234-4321-8765-abcdefabcdef"
        ));
        assert!(!Instance::is_valid_id("../evil"));
        assert!(!Instance::is_valid_id(""));
        assert!(!Instance::is_valid_id("a/b"));
        assert!(!Instance::is_valid_id("a\\b"));
    }
}
