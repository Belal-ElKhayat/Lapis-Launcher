//! NeoForge loader support.
//!
//! Version lists come from NeoForge's Maven metadata. Installation runs the
//! official installer jar headlessly (`java -jar ... --installClient`) in the
//! shared directory, so the installer itself runs its patch processors.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::download::progress::ProgressSink;
use crate::download::queue::{DownloadItem, DownloadOptions, DownloadQueue};
use crate::error::{LauncherError, Result};
use crate::http::{HttpBackend, HttpRequest, SharedHttp};
use crate::instances::model::LoaderKind;
use crate::loaders::{
    find_installed_version, installer_cache_dir, parse_maven_metadata, run_java_installer,
    select_loader_versions, LoaderVersionInfo,
};
use crate::paths::AppPaths;

pub const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";

/// Returns (maven group path, artifact id, version prefix for this MC version).
pub fn neoforge_coordinates(mc_version: &str) -> (&'static str, &'static str, String) {
    if mc_version == "1.20.1" {
        ("net/neoforged/forge", "forge", "1.20.1-".to_string())
    } else if let Some(rest) = mc_version.strip_prefix("1.") {
        ("net/neoforged/neoforge", "neoforge", format!("{rest}."))
    } else {
        (
            "net/neoforged/neoforge",
            "neoforge",
            format!("{mc_version}."),
        )
    }
}

pub fn metadata_url(mc_version: &str) -> String {
    let (group, _, _) = neoforge_coordinates(mc_version);
    format!("{NEOFORGE_MAVEN}/{group}/maven-metadata.xml")
}

/// Installer download URL and file name for a NeoForge version.
pub fn installer_info(mc_version: &str, loader_version: &str) -> (String, String) {
    let (group, artifact, _) = neoforge_coordinates(mc_version);
    let file = format!("{artifact}-{loader_version}-installer.jar");
    (
        format!("{NEOFORGE_MAVEN}/{group}/{loader_version}/{file}"),
        file,
    )
}

pub async fn list_loader_versions(
    http: &dyn HttpBackend,
    mc_version: &str,
) -> Result<Vec<LoaderVersionInfo>> {
    let url = metadata_url(mc_version);
    let resp = http.send(HttpRequest::get(&url)).await?;
    if !resp.is_success() {
        return Err(LauncherError::HttpStatus {
            status: resp.status,
            url,
        });
    }
    let all = parse_maven_metadata(&resp.body);
    let (_, _, prefix) = neoforge_coordinates(mc_version);
    Ok(select_loader_versions(&all, &prefix)
        .into_iter()
        .map(|version| LoaderVersionInfo {
            version,
            stable: true,
        })
        .collect())
}

/// Download and run the NeoForge installer. Returns the generated version id.
#[allow(clippy::too_many_arguments)]
pub async fn install(
    http: SharedHttp,
    queue: &DownloadQueue,
    java: &Path,
    paths: &AppPaths,
    mc_version: &str,
    loader_version: &str,
    progress: ProgressSink,
    task_id: &str,
    cancel: CancellationToken,
) -> Result<String> {
    let _ = http;
    let (url, file_name) = installer_info(mc_version, loader_version);
    let cache_dir = installer_cache_dir(paths);
    let jar = cache_dir.join(&file_name);
    std::fs::create_dir_all(&cache_dir)?;
    queue
        .run(
            vec![DownloadItem::new(url, jar.clone()).label(file_name.clone())],
            DownloadOptions {
                concurrency: 1,
                ..Default::default()
            },
            progress,
            task_id,
            &format!("Downloading NeoForge {loader_version} installer"),
            cancel.clone(),
        )
        .await?;

    let shared = paths.shared_dir();
    ensure_launcher_profiles(&shared)?;
    let out = run_java_installer(
        java,
        &jar,
        &["--installClient".to_string()],
        &shared,
        &cancel,
    )
    .await?;
    if !out.success {
        let tail: Vec<&str> = out.output.lines().rev().take(6).collect();
        return Err(LauncherError::Other(format!(
            "The NeoForge installer failed (exit code {:?}). {}",
            out.exit_code,
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        )));
    }
    find_installed_version(paths, mc_version, LoaderKind::NeoForge).ok_or_else(|| {
        LauncherError::Other(
            "The NeoForge installer finished but no NeoForge version file was found.".into(),
        )
    })
}

/// Forge/NeoForge installers expect a `launcher_profiles.json` file.
pub fn ensure_launcher_profiles(shared: &Path) -> Result<()> {
    let path = shared.join("launcher_profiles.json");
    if !path.exists() {
        std::fs::create_dir_all(shared)?;
        std::fs::write(
            &path,
            r#"{"profiles":{},"selectedProfile":"","clientToken":"lapis-launcher","launcherVersion":{"name":"2.6.0","format":21}}"#,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_per_mc_version() {
        assert_eq!(neoforge_coordinates("1.21.1").0, "net/neoforged/neoforge");
        assert_eq!(neoforge_coordinates("1.21.1").2, "21.1.");
        assert_eq!(neoforge_coordinates("1.21").2, "21.");
        assert_eq!(neoforge_coordinates("1.20.1").0, "net/neoforged/forge");
        assert_eq!(neoforge_coordinates("1.20.1").2, "1.20.1-");
        assert_eq!(neoforge_coordinates("26.4.1").2, "26.4.1.");
    }

    #[test]
    fn installer_urls() {
        let (url, name) = installer_info("1.21.1", "21.1.72");
        assert_eq!(url, "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.1.72/neoforge-21.1.72-installer.jar");
        assert_eq!(name, "neoforge-21.1.72-installer.jar");
        let (url, _) = installer_info("1.20.1", "1.20.1-47.1.106");
        assert!(url
            .ends_with("/net/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar"));
        assert_eq!(
            metadata_url("1.21.1"),
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml"
        );
    }

    #[test]
    fn launcher_profiles_is_created() {
        let dir = tempfile::tempdir().unwrap();
        ensure_launcher_profiles(dir.path()).unwrap();
        let text = std::fs::read_to_string(dir.path().join("launcher_profiles.json")).unwrap();
        assert!(text.contains("profiles"));
    }
}
