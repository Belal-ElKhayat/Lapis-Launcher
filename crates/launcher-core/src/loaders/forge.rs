//! Forge loader support.
//!
//! Version lists come from Forge's Maven metadata (`<mc>-<forge>`). Like
//! NeoForge, installation runs the official installer jar headlessly in the
//! shared directory.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::download::progress::ProgressSink;
use crate::download::queue::{DownloadItem, DownloadOptions, DownloadQueue};
use crate::error::{LauncherError, Result};
use crate::http::{HttpBackend, HttpRequest, SharedHttp};
use crate::instances::model::LoaderKind;
use crate::loaders::neoforge::ensure_launcher_profiles;
use crate::loaders::{
    find_installed_version, installer_cache_dir, parse_maven_metadata, run_java_installer,
    select_loader_versions, LoaderVersionInfo,
};
use crate::paths::AppPaths;

pub const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
pub const FORGE_METADATA_URL: &str =
    "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml";

/// Installer download URL and file name for a full Forge version
/// (e.g. `1.20.1-47.3.0`).
pub fn installer_info(full_version: &str) -> (String, String) {
    let file = format!("forge-{full_version}-installer.jar");
    (
        format!("{FORGE_MAVEN}/net/minecraftforge/forge/{full_version}/{file}"),
        file,
    )
}

/// Forge versions for a Minecraft version (full `mc-forge` version strings),
/// newest first.
pub async fn list_loader_versions(
    http: &dyn HttpBackend,
    mc_version: &str,
) -> Result<Vec<LoaderVersionInfo>> {
    let resp = http.send(HttpRequest::get(FORGE_METADATA_URL)).await?;
    if !resp.is_success() {
        return Err(LauncherError::HttpStatus {
            status: resp.status,
            url: FORGE_METADATA_URL.to_string(),
        });
    }
    let all = parse_maven_metadata(&resp.body);
    let prefix = format!("{mc_version}-");
    Ok(select_loader_versions(&all, &prefix)
        .into_iter()
        .map(|version| LoaderVersionInfo {
            version,
            stable: true,
        })
        .collect())
}

/// Normalise a stored Forge loader version to the full `mc-forge` form.
pub fn full_version(mc_version: &str, loader_version: &str) -> String {
    if loader_version.starts_with(&format!("{mc_version}-")) {
        loader_version.to_string()
    } else {
        format!("{mc_version}-{loader_version}")
    }
}

/// Download and run the Forge installer. Returns the generated version id.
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
    let full = full_version(mc_version, loader_version);
    let (url, file_name) = installer_info(&full);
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
            &format!("Downloading Forge {full} installer"),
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
            "The Forge installer failed (exit code {:?}). {}",
            out.exit_code,
            tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
        )));
    }
    find_installed_version(paths, mc_version, LoaderKind::Forge).ok_or_else(|| {
        LauncherError::Other(
            "The Forge installer finished but no Forge version file was found.".into(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_urls() {
        let (url, name) = installer_info("1.20.1-47.3.0");
        assert_eq!(url, "https://maven.minecraftforge.net/net/minecraftforge/forge/1.20.1-47.3.0/forge-1.20.1-47.3.0-installer.jar");
        assert_eq!(name, "forge-1.20.1-47.3.0-installer.jar");
    }

    #[test]
    fn full_version_normalisation() {
        assert_eq!(full_version("1.20.1", "47.3.0"), "1.20.1-47.3.0");
        assert_eq!(full_version("1.20.1", "1.20.1-47.3.0"), "1.20.1-47.3.0");
    }

    #[test]
    fn filters_metadata_by_mc_version() {
        let xml = "<versions><version>1.20.1-47.3.0</version><version>1.20.1-47.2.0</version><version>1.20.2-48.0.1</version><version>1.12.2-14.23.5.2860</version></versions>";
        let all = parse_maven_metadata(xml);
        let picked = select_loader_versions(&all, "1.20.1-");
        assert_eq!(picked, vec!["1.20.1-47.3.0", "1.20.1-47.2.0"]);
        assert_eq!(select_loader_versions(&all, "1.12.2-").len(), 1);
    }
}
