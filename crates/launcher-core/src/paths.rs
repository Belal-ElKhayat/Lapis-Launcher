//! Platform-correct paths with an optional portable mode.
//!
//! Normal mode uses the `directories` crate:
//!   - config:  OS config dir
//!   - data:    OS data dir (instances, shared cache, runtimes, database)
//!   - cache:   OS cache dir (metadata cache)
//!
//! Portable mode: if a file named `portable` exists next to the executable,
//! everything lives under `<exe dir>/data`.

use std::path::{Path, PathBuf};

use directories::ProjectDirs;

use crate::brand::APP_DIR_NAME;
use crate::error::Result;

#[derive(Clone, Debug)]
pub struct AppPaths {
    /// Root of the portable data directory, when running in portable mode.
    pub root: PathBuf,
    pub portable: bool,
    pub config_dir: PathBuf,
    pub data_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl AppPaths {
    /// Resolve paths for the current process.
    pub fn discover() -> Self {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("portable").exists() {
                    return Self::portable_at(dir.join("data"));
                }
            }
        }
        let dirs = ProjectDirs::from("dev", APP_DIR_NAME, APP_DIR_NAME).unwrap_or_else(|| {
            // Last resort: current directory. Should never happen on supported OSes.
            ProjectDirs::from("", "", ".").expect("project dirs")
        });
        Self {
            root: dirs.data_dir().to_path_buf(),
            portable: false,
            config_dir: dirs.config_dir().to_path_buf(),
            data_dir: dirs.data_dir().to_path_buf(),
            cache_dir: dirs.cache_dir().to_path_buf(),
        }
    }

    /// Portable layout rooted at `data`.
    pub fn portable_at(data: impl Into<PathBuf>) -> Self {
        let root = data.into();
        Self {
            config_dir: root.join("config"),
            data_dir: root.clone(),
            cache_dir: root.join("cache"),
            root,
            portable: true,
        }
    }

    /// Test-friendly layout rooted at a single directory.
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            config_dir: root.join("config"),
            data_dir: root.join("data"),
            cache_dir: root.join("cache"),
            root,
            portable: false,
        }
    }

    /// Create every directory used by the launcher.
    pub fn ensure(&self) -> Result<()> {
        for dir in [
            &self.config_dir,
            &self.data_dir,
            &self.cache_dir,
            &self.instances_dir(),
            &self.shared_dir(),
            &self.versions_dir(),
            &self.libraries_dir(),
            &self.assets_dir(),
            &self.indexes_dir(),
            &self.objects_dir(),
            &self.log_configs_dir(),
            &self.runtimes_dir(),
            &self.meta_cache_dir(),
            &self.trash_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("lapis.db")
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.data_dir.join("instances")
    }

    /// Deleted instances are moved here so the user can recover them manually.
    pub fn trash_dir(&self) -> PathBuf {
        self.data_dir.join("trash")
    }

    pub fn shared_dir(&self) -> PathBuf {
        self.data_dir.join("shared")
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.shared_dir().join("versions")
    }

    pub fn version_dir(&self, version_id: &str) -> PathBuf {
        self.versions_dir().join(version_id)
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.shared_dir().join("libraries")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.shared_dir().join("assets")
    }

    pub fn indexes_dir(&self) -> PathBuf {
        self.assets_dir().join("indexes")
    }

    pub fn objects_dir(&self) -> PathBuf {
        self.assets_dir().join("objects")
    }

    /// Legacy `virtual` asset layout for pre-1.7 versions.
    pub fn virtual_assets_dir(&self, index_id: &str) -> PathBuf {
        self.assets_dir().join("virtual").join(index_id)
    }

    pub fn log_configs_dir(&self) -> PathBuf {
        self.assets_dir().join("log_configs")
    }

    /// Where downloaded Java runtimes live.
    pub fn runtimes_dir(&self) -> PathBuf {
        self.data_dir.join("runtimes")
    }

    /// Metadata cache (version manifest, loaders, ...).
    pub fn meta_cache_dir(&self) -> PathBuf {
        self.cache_dir.join("meta")
    }

    /// Encrypted token file used when the OS keychain is not available.
    pub fn tokens_file(&self) -> PathBuf {
        self.config_dir.join("tokens.enc")
    }

    pub fn tokens_key_file(&self) -> PathBuf {
        self.config_dir.join("tokens.key")
    }

    /// Optional local config (`config.local.toml`) next to the executable or
    /// in the config directory.
    pub fn local_config_candidates(&self) -> Vec<PathBuf> {
        let mut candidates = vec![self.config_dir.join("config.local.toml")];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("config.local.toml"));
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd.join("config.local.toml"));
        }
        candidates
    }
}

/// Join a relative path onto `base`, rejecting traversal outside `base`.
pub fn safe_join(base: &Path, relative: &str) -> Result<PathBuf> {
    use crate::error::LauncherError;
    let rel = relative.replace('\\', "/");
    if rel.starts_with('/') || rel.contains(':') {
        return Err(LauncherError::InvalidInput(format!(
            "unsafe path in archive: {relative}"
        )));
    }
    let mut out = base.to_path_buf();
    for part in rel.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(LauncherError::InvalidInput(format!(
                "unsafe path in archive: {relative}"
            )));
        }
        out.push(part);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_layout() {
        let p = AppPaths::portable_at("/tmp/lapis");
        assert!(p.portable);
        assert_eq!(p.data_dir, PathBuf::from("/tmp/lapis"));
        assert_eq!(p.config_dir, PathBuf::from("/tmp/lapis/config"));
        assert_eq!(p.instances_dir(), PathBuf::from("/tmp/lapis/instances"));
    }

    #[test]
    fn safe_join_rejects_traversal() {
        let base = Path::new("/base");
        assert_eq!(
            safe_join(base, "mods/a.jar").unwrap(),
            PathBuf::from("/base/mods/a.jar")
        );
        assert!(safe_join(base, "../evil.txt").is_err());
        assert!(safe_join(base, "mods/../../evil.txt").is_err());
        assert!(safe_join(base, "/abs/evil.txt").is_err());
        assert!(safe_join(base, "C:/evil.txt").is_err());
    }
}
