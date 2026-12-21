//! Launcher-wide settings. Persisted as JSON in the SQLite `settings` table.
//!
//! Runtime-only secrets (the Azure client ID) live in `LAPIS_MS_CLIENT_ID`
//! or a gitignored `config.local.toml`, never in the database or repo.

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::paths::AppPaths;

pub const THEMES: &[&str] = &["lapis", "midnight", "ember", "daylight"];
pub const ANIMATION_LEVELS: &[&str] = &["full", "reduced", "off"];
pub const JVM_PRESETS: &[&str] = &["balanced", "low-memory", "performance"];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// UI theme id: lapis | midnight | ember | daylight.
    pub theme: String,
    /// Optional accent override (hex). `None` = use the theme accent.
    pub accent: Option<String>,
    /// Animation level: full | reduced | off.
    pub animations: String,
    /// Default maximum memory for new instances (MiB).
    pub default_memory_mb: u32,
    /// Default GC preset for new instances.
    pub jvm_preset: String,
    /// Download concurrency (1–32).
    pub download_concurrency: usize,
    /// Global Java override (path to java executable).
    pub default_java_path: Option<String>,
    /// Show snapshots and old versions in the version picker.
    pub show_snapshots: bool,
    /// Reveal experimental editions (Horizon, Bedrock stubs) in the UI.
    pub experimental_editions: bool,
    /// Minimise / hide the launcher window while the game runs.
    pub hide_on_launch: bool,
    /// Ask before deleting an instance.
    pub confirm_delete: bool,
    /// Show the splash animation.
    pub show_splash: bool,
    /// Whether the user finished the first-run welcome.
    pub onboarding_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "lapis".into(),
            accent: None,
            animations: "full".into(),
            default_memory_mb: 4096,
            jvm_preset: "balanced".into(),
            download_concurrency: 12,
            default_java_path: None,
            show_snapshots: false,
            experimental_editions: false,
            hide_on_launch: false,
            confirm_delete: true,
            show_splash: true,
            onboarding_done: false,
        }
    }
}

impl Settings {
    /// Clamp values to sane ranges and reset unknown enum values.
    pub fn sanitize(mut self) -> Self {
        if !THEMES.contains(&self.theme.as_str()) {
            self.theme = "lapis".into();
        }
        if !ANIMATION_LEVELS.contains(&self.animations.as_str()) {
            self.animations = "full".into();
        }
        if !JVM_PRESETS.contains(&self.jvm_preset.as_str()) {
            self.jvm_preset = "balanced".into();
        }
        self.default_memory_mb = self.default_memory_mb.clamp(512, 65_536);
        self.download_concurrency = self.download_concurrency.clamp(1, 32);
        if let Some(accent) = &self.accent {
            let ok = accent.len() == 7
                && accent.starts_with('#')
                && accent[1..].chars().all(|c| c.is_ascii_hexdigit());
            if !ok {
                self.accent = None;
            }
        }
        self
    }
}

/// Load the Microsoft (Azure) client ID from, in order:
/// 1. the `LAPIS_MS_CLIENT_ID` environment variable,
/// 2. a `config.local.toml` file (`ms_client_id = "..."`) in the config dir,
///    next to the executable, or in the current directory.
pub fn load_ms_client_id(paths: &AppPaths) -> Option<String> {
    if let Ok(v) = std::env::var("LAPIS_MS_CLIENT_ID") {
        let v = v.trim().to_string();
        if !v.is_empty() {
            return Some(v);
        }
    }
    for candidate in paths.local_config_candidates() {
        if let Ok(text) = std::fs::read_to_string(&candidate) {
            if let Some(id) = parse_local_config_client_id(&text) {
                return Some(id);
            }
        }
    }
    None
}

/// Minimal parser for `config.local.toml` so we do not need a TOML dependency.
/// Recognises `ms_client_id = "..."` (optionally under a `[microsoft]` table).
pub fn parse_local_config_client_id(text: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "ms_client_id" {
            continue;
        }
        let value = value.trim().trim_matches('"').trim_matches('\'').trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

/// Persist settings into the database.
pub fn save_settings(db: &crate::db::Database, settings: &Settings) -> Result<()> {
    let json = serde_json::to_string(settings)?;
    db.set_setting("app", &json)
}

/// Load settings from the database, falling back to defaults.
pub fn load_settings(db: &crate::db::Database) -> Result<Settings> {
    match db.get_setting("app")? {
        Some(json) => {
            let parsed: Settings = serde_json::from_str(&json).unwrap_or_default();
            Ok(parsed.sanitize())
        }
        None => Ok(Settings::default()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let s = Settings::default().sanitize();
        assert_eq!(s.theme, "lapis");
        assert_eq!(s.animations, "full");
        assert!(THEMES.contains(&s.theme.as_str()));
    }

    #[test]
    fn sanitize_clamps_and_resets() {
        let s = Settings {
            theme: "neon".into(),
            animations: "warp".into(),
            default_memory_mb: 10,
            download_concurrency: 500,
            accent: Some("red".into()),
            ..Default::default()
        }
        .sanitize();
        assert_eq!(s.theme, "lapis");
        assert_eq!(s.default_memory_mb, 512);
        assert_eq!(s.download_concurrency, 32);
        assert_eq!(s.accent, None);
    }

    #[test]
    fn settings_roundtrip_json() {
        let s = Settings {
            theme: "ember".into(),
            accent: Some("#ff8800".into()),
            animations: "reduced".into(),
            default_memory_mb: 3072,
            ..Default::default()
        };
        let json = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn partial_json_uses_defaults() {
        let s: Settings = serde_json::from_str(r#"{"theme":"midnight"}"#).unwrap();
        assert_eq!(s.theme, "midnight");
        assert_eq!(s.default_memory_mb, 4096);
    }

    #[test]
    fn parses_local_config() {
        let text = "# comment\n[account]\nms_client_id = \"abc-123\"\n";
        assert_eq!(parse_local_config_client_id(text), Some("abc-123".into()));
        assert_eq!(parse_local_config_client_id("other = 1"), None);
    }
}
