//! Automatic Java runtime download: Mojang's runtime manifest first, then
//! Eclipse Adoptium (Temurin) as a fallback. Runtimes are stored under
//! `<data>/runtimes/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::archive::{extract_tar_gz, extract_zip, find_java_executable};
use crate::download::progress::ProgressSink;
use crate::download::queue::{DownloadItem, DownloadOptions, DownloadQueue};
use crate::download::verify::HashAlgo;
use crate::error::{LauncherError, Result};
use crate::http::{HttpBackend, HttpRequest, SharedHttp};
use crate::java::detect::{detect_installed, probe_java, select_java, JavaInstall};
use crate::paths::{safe_join, AppPaths};
use crate::versions::rules::{current_arch, current_os, Arch, OsName};

pub const RUNTIME_INDEX_URL: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
pub const ADOPTIUM_LATEST_URL: &str = "https://api.adoptium.net/v3/assets/latest";

/// Known component names per Java major (newest first).
pub fn mojang_component_for_major(major: u32) -> Option<&'static str> {
    match major {
        25 => Some("java-runtime-epsilon"),
        21 => Some("java-runtime-delta"),
        17 => Some("java-runtime-gamma"),
        16 => Some("java-runtime-alpha"),
        8 => Some("jre-legacy"),
        _ => None,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ManifestRef {
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuntimeVersion {
    pub name: String,
    #[serde(default)]
    pub released: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuntimeIndexEntry {
    pub manifest: ManifestRef,
    pub version: RuntimeVersion,
}

/// platform → component → available builds.
pub type RuntimeIndex = BTreeMap<String, BTreeMap<String, Vec<RuntimeIndexEntry>>>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuntimeDownload {
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuntimeDownloads {
    pub raw: RuntimeDownload,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuntimeFileEntry {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub executable: bool,
    #[serde(default)]
    pub downloads: Option<RuntimeDownloads>,
    #[serde(default)]
    pub target: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct RuntimeManifest {
    pub files: BTreeMap<String, RuntimeFileEntry>,
}

/// Parse a major version from names like "17.0.21.1-1" or "25.0.5.1-1".
fn major_from_runtime_name(name: &str) -> Option<u32> {
    let first = name
        .split(|c: char| !c.is_ascii_digit())
        .find(|s| !s.is_empty())?;
    first.parse().ok()
}

/// Choose the runtime component for a platform and Java major.
pub fn select_runtime_component(
    index: &RuntimeIndex,
    platform: &str,
    major: u32,
    hint: Option<&str>,
) -> Option<(String, RuntimeIndexEntry)> {
    let components = index.get(platform)?;
    if let Some(hint) = hint {
        if let Some(entries) = components.get(hint) {
            if let Some(entry) = entries.first() {
                return Some((hint.to_string(), entry.clone()));
            }
        }
    }
    // Pick the newest non-snapshot component whose version name starts with
    // the requested major.
    let mut candidates: Vec<(&String, &RuntimeIndexEntry)> = Vec::new();
    for (component, entries) in components {
        if component.contains("snapshot") {
            continue;
        }
        for entry in entries {
            if major_from_runtime_name(&entry.version.name) == Some(major) {
                candidates.push((component, entry));
            }
        }
    }
    // Prefer well-known names for the requested major, then newest release date.
    let preferred = mojang_component_for_major(major);
    candidates.sort_by(|a, b| {
        let a_pref = Some(a.0.as_str()) == preferred;
        let b_pref = Some(b.0.as_str()) == preferred;
        b_pref
            .cmp(&a_pref)
            .then_with(|| b.1.version.released.cmp(&a.1.version.released))
    });
    candidates
        .first()
        .map(|(component, entry)| ((*component).clone(), (*entry).clone()))
}

#[derive(Debug, Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
    #[serde(default)]
    release: Option<AdoptiumRelease>,
}

#[derive(Debug, Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Debug, Deserialize)]
struct AdoptiumPackage {
    #[serde(default)]
    checksum: Option<String>,
    link: String,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AdoptiumRelease {
    #[serde(default)]
    name: Option<String>,
}

pub fn adoptium_os(os: OsName) -> &'static str {
    match os {
        OsName::Windows => "windows",
        OsName::MacOs => "mac",
        OsName::Linux => "linux",
    }
}

pub fn adoptium_arch(arch: Arch) -> &'static str {
    match arch {
        Arch::X86_64 => "x64",
        Arch::Arm64 => "aarch64",
        Arch::X86 => "x86",
    }
}

pub struct RuntimeManager {
    http: SharedHttp,
    paths: AppPaths,
}

impl RuntimeManager {
    pub fn new(http: SharedHttp, paths: AppPaths) -> Self {
        Self { http, paths }
    }

    /// Runtimes previously downloaded by the launcher.
    pub fn managed_runtimes(&self) -> Vec<JavaInstall> {
        let root = self.paths.runtimes_dir();
        let mut out = Vec::new();
        let Ok(components) = std::fs::read_dir(&root) else {
            return out;
        };
        for component in components.flatten() {
            if !component.path().is_dir() {
                continue;
            }
            let Ok(versions) = std::fs::read_dir(component.path()) else {
                continue;
            };
            for version in versions.flatten() {
                if !version.path().is_dir() || version.file_name() == "downloads" {
                    continue;
                }
                if let Some(exe) = find_java_executable(&version.path()) {
                    if let Some(install) = probe_java(&exe, "managed", true) {
                        out.push(install);
                    }
                }
            }
        }
        out
    }

    /// Return a usable Java install for `required_major`, downloading one if
    /// necessary. Order: any detected/managed runtime → Mojang runtime →
    /// Adoptium Temurin.
    pub async fn ensure_java(
        &self,
        required_major: u32,
        component_hint: Option<&str>,
        progress: ProgressSink,
        task_id: &str,
        cancel: CancellationToken,
    ) -> Result<JavaInstall> {
        let mut candidates = detect_installed();
        candidates.extend(self.managed_runtimes());
        if let Some(found) = select_java(required_major, &candidates) {
            if found.major == required_major {
                return Ok(found);
            }
        }
        match self
            .install_mojang(
                required_major,
                component_hint,
                progress.clone(),
                task_id,
                &cancel,
            )
            .await
        {
            Ok(Some(install)) => return Ok(install),
            Ok(None) => tracing::info!(
                required_major,
                "no Mojang runtime for this Java version; using Adoptium"
            ),
            Err(LauncherError::Cancelled) => return Err(LauncherError::Cancelled),
            Err(e) => {
                tracing::warn!(error = %e, "Mojang runtime download failed; trying Adoptium")
            }
        }
        let install = self
            .install_adoptium(required_major, progress, task_id, &cancel)
            .await?;
        Ok(install)
    }

    async fn fetch_runtime_index(&self) -> Result<RuntimeIndex> {
        let cache_file = self.paths.meta_cache_dir().join("java_runtime_all.json");
        match self.http.send(HttpRequest::get(RUNTIME_INDEX_URL)).await {
            Ok(resp) if resp.is_success() => {
                let index: RuntimeIndex = resp.json()?;
                if let Some(parent) = cache_file.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&cache_file, &resp.body);
                Ok(index)
            }
            Ok(resp) => match std::fs::read_to_string(&cache_file) {
                Ok(text) => Ok(serde_json::from_str(&text)?),
                Err(_) => Err(LauncherError::HttpStatus {
                    status: resp.status,
                    url: RUNTIME_INDEX_URL.into(),
                }),
            },
            Err(e) => match std::fs::read_to_string(&cache_file) {
                Ok(text) => Ok(serde_json::from_str(&text)?),
                Err(_) => Err(e),
            },
        }
    }

    async fn install_mojang(
        &self,
        major: u32,
        hint: Option<&str>,
        progress: ProgressSink,
        task_id: &str,
        cancel: &CancellationToken,
    ) -> Result<Option<JavaInstall>> {
        let index = self.fetch_runtime_index().await?;
        let platform = current_os().runtime_platform(current_arch());
        let Some((component, entry)) = select_runtime_component(&index, platform, major, hint)
        else {
            return Ok(None);
        };
        let manifest_resp = self
            .http
            .send(HttpRequest::get(&entry.manifest.url))
            .await?;
        if !manifest_resp.is_success() {
            return Err(LauncherError::HttpStatus {
                status: manifest_resp.status,
                url: entry.manifest.url.clone(),
            });
        }
        if let Some(want) = &entry.manifest.sha1 {
            let got = crate::download::verify::sha1_bytes(manifest_resp.body.as_bytes());
            if !got.eq_ignore_ascii_case(want) {
                return Err(LauncherError::HashMismatch {
                    path: entry.manifest.url.clone(),
                    expected: want.clone(),
                    actual: got,
                });
            }
        }
        let manifest: RuntimeManifest = serde_json::from_str(&manifest_resp.body)?;
        let install_dir = self
            .paths
            .runtimes_dir()
            .join(&component)
            .join(sanitize_component(&entry.version.name));
        std::fs::create_dir_all(&install_dir)?;

        let mut items = Vec::new();
        let mut executables: Vec<PathBuf> = Vec::new();
        let mut links: Vec<(PathBuf, String)> = Vec::new();
        for (rel, file) in &manifest.files {
            let target = safe_join(&install_dir, rel)?;
            match file.kind.as_str() {
                "directory" => {
                    std::fs::create_dir_all(&target)?;
                }
                "link" => {
                    if let Some(link_target) = &file.target {
                        links.push((target, link_target.clone()));
                    }
                }
                "file" => {
                    let Some(downloads) = &file.downloads else {
                        continue;
                    };
                    let raw = &downloads.raw;
                    items.push(
                        DownloadItem::new(raw.url.clone(), target.clone())
                            .sha1(raw.sha1.clone().unwrap_or_default())
                            .size(raw.size)
                            .label(rel.clone()),
                    );
                    if file.executable {
                        executables.push(target);
                    }
                }
                _ => {}
            }
        }

        let queue = DownloadQueue::new()?;
        let opts = DownloadOptions {
            concurrency: 12,
            ..Default::default()
        };
        let label = format!("Java {} runtime", major);
        queue
            .run(items, opts, progress, task_id, &label, cancel.clone())
            .await?;

        // Create symlinks (Unix only) after all targets exist.
        #[cfg(unix)]
        for (link, target) in &links {
            if let Some(parent) = link.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::remove_file(link);
            let _ = std::os::unix::fs::symlink(target, link);
        }
        #[cfg(not(unix))]
        let _ = &links;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for exe in &executables {
                let _ = std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755));
            }
        }
        #[cfg(not(unix))]
        let _ = &executables;

        finish_runtime(&install_dir, major, &entry.version.name, Some("Mojang")).map(Some)
    }

    async fn install_adoptium(
        &self,
        major: u32,
        progress: ProgressSink,
        task_id: &str,
        cancel: &CancellationToken,
    ) -> Result<JavaInstall> {
        let arch = current_arch();
        let os = current_os();
        let url = format!(
            "{ADOPTIUM_LATEST_URL}/{major}/hotspot?architecture={}&image_type=jre&os={}&vendor=eclipse",
            adoptium_arch(arch),
            adoptium_os(os)
        );
        let resp = self
            .http
            .send(HttpRequest::get(&url).header("Accept", "application/json"))
            .await?;
        if !resp.is_success() {
            return Err(LauncherError::Auth(format!(
                "Could not find a Java {major} runtime to download (Adoptium HTTP {}). Install Java {major} manually and set it in Settings.",
                resp.status
            )));
        }
        let assets: Vec<AdoptiumAsset> = resp.json()?;
        let asset = assets.into_iter().next().ok_or_else(|| {
            LauncherError::Java(format!(
                "No Java {major} runtime is available for this platform from Adoptium."
            ))
        })?;
        let package = asset.binary.package;
        let file_name = package.name.clone().unwrap_or_else(|| {
            format!(
                "adoptium-jre-{major}.{}",
                if os == OsName::Windows {
                    "zip"
                } else {
                    "tar.gz"
                }
            )
        });
        let downloads_dir = self.paths.runtimes_dir().join("downloads");
        let archive_path = downloads_dir.join(sanitize_component(&file_name));
        let install_dir = self.paths.runtimes_dir().join(format!("temurin-{major}"));
        if let Some(exe) = find_java_executable(&install_dir) {
            if let Some(install) = probe_java(&exe, "managed", true) {
                return Ok(install);
            }
        }

        let item = DownloadItem::new(package.link.clone(), archive_path.clone())
            .sha256(package.checksum.clone().unwrap_or_default())
            .size(package.size)
            .label(file_name.clone());
        let queue = DownloadQueue::new()?;
        let label = format!("Java {major} runtime (Temurin)");
        queue
            .run(
                vec![item],
                DownloadOptions {
                    concurrency: 1,
                    ..Default::default()
                },
                progress.clone(),
                task_id,
                &label,
                cancel.clone(),
            )
            .await?;

        // Extract off the async runtime.
        let archive_clone = archive_path.clone();
        let install_clone = install_dir.clone();
        let is_zip = archive_path
            .extension()
            .map(|e| e.eq_ignore_ascii_case("zip"))
            .unwrap_or(false);
        tokio::task::spawn_blocking(move || -> Result<()> {
            let _ = std::fs::remove_dir_all(&install_clone);
            std::fs::create_dir_all(&install_clone)?;
            if is_zip {
                extract_zip(&archive_clone, &install_clone)?;
            } else {
                extract_tar_gz(&archive_clone, &install_clone)?;
            }
            Ok(())
        })
        .await
        .map_err(|e| LauncherError::Java(format!("extraction task failed: {e}")))??;
        let _ = std::fs::remove_file(&archive_path);
        let release_name = asset.release.and_then(|r| r.name);
        finish_runtime(
            &install_dir,
            major,
            release_name
                .as_deref()
                .unwrap_or(&format!("temurin-{major}")),
            Some("Eclipse Adoptium"),
        )
    }
}

fn finish_runtime(
    install_dir: &Path,
    major: u32,
    version_name: &str,
    vendor: Option<&str>,
) -> Result<JavaInstall> {
    let exe = find_java_executable(install_dir).ok_or_else(|| {
        LauncherError::Java(format!(
            "The downloaded runtime in {} does not contain a java executable.",
            install_dir.display()
        ))
    })?;
    if let Some(mut install) = probe_java(&exe, "managed", true) {
        if install.major == 0 {
            install.major = major;
        }
        return Ok(install);
    }
    // The probe failed (for example `java -version` cannot run here) but the
    // binary exists; trust the runtime manifest.
    Ok(JavaInstall {
        path: exe,
        major,
        version: version_name.to_string(),
        arch: Some(current_arch()),
        vendor: vendor.map(str::to_string),
        source: "managed".into(),
        managed: true,
    })
}

fn sanitize_component(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Verify a downloaded runtime directory's integrity flag (no-op helper kept
/// for symmetry with future signature checks).
pub fn runtime_marker(install_dir: &Path) -> PathBuf {
    install_dir.join(".lapis-runtime")
}

#[allow(dead_code)]
fn _unused(_: &dyn HttpBackend, _: HashAlgo, _: Arc<()>) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn index() -> RuntimeIndex {
        serde_json::from_str(include_str!("../../tests/fixtures/java_runtime_all.json")).unwrap()
    }

    #[test]
    fn parses_runtime_index_fixture() {
        let idx = index();
        assert!(idx.contains_key("windows-x64"));
        assert!(idx.contains_key("mac-os-arm64"));
        assert!(idx.contains_key("linux"));
    }

    #[test]
    fn selects_component_by_major_and_hint() {
        let idx = index();
        let (c, e) = select_runtime_component(&idx, "windows-x64", 25, None).unwrap();
        assert_eq!(c, "java-runtime-epsilon");
        assert!(e.version.name.starts_with("25."));
        let (c, _) = select_runtime_component(&idx, "windows-x64", 21, None).unwrap();
        assert_eq!(c, "java-runtime-delta");
        let (c, _) =
            select_runtime_component(&idx, "linux", 17, Some("java-runtime-beta")).unwrap();
        assert_eq!(c, "java-runtime-beta");
        let (c, _) =
            select_runtime_component(&idx, "mac-os-arm64", 17, Some("does-not-exist")).unwrap();
        assert!(c.starts_with("java-runtime-"));
        assert!(select_runtime_component(&idx, "windows-x64", 99, None).is_none());
        assert!(select_runtime_component(&idx, "unknown-platform", 21, None).is_none());
    }

    #[test]
    fn parses_runtime_manifest_fixture() {
        let m: RuntimeManifest = serde_json::from_str(include_str!(
            "../../tests/fixtures/java_runtime_manifest.json"
        ))
        .unwrap();
        assert!(m.files.contains_key("bin/java.exe"));
        let java = &m.files["bin/java.exe"];
        assert_eq!(java.kind, "file");
        assert!(java.executable);
        let raw = &java.downloads.as_ref().unwrap().raw;
        assert!(raw.url.starts_with("https://"));
        assert!(raw.sha1.is_some());
        assert_eq!(m.files["bin"].kind, "directory");

        let mac: RuntimeManifest = serde_json::from_str(include_str!(
            "../../tests/fixtures/java_runtime_manifest_mac.json"
        ))
        .unwrap();
        assert!(mac.files.contains_key("jre.bundle/Contents/Home/bin/java"));
    }

    #[test]
    fn adoptium_names() {
        assert_eq!(adoptium_os(OsName::Windows), "windows");
        assert_eq!(adoptium_os(OsName::MacOs), "mac");
        assert_eq!(adoptium_arch(Arch::Arm64), "aarch64");
        assert_eq!(adoptium_arch(Arch::X86_64), "x64");
    }

    #[test]
    fn parses_adoptium_fixture() {
        let assets: Vec<AdoptiumAsset> =
            serde_json::from_str(include_str!("../../tests/fixtures/adoptium_latest.json"))
                .unwrap();
        assert!(!assets.is_empty());
        let p = &assets[0].binary.package;
        assert!(p.link.starts_with("https://"));
        assert!(p.checksum.is_some());
        assert!(p.name.as_ref().unwrap().ends_with(".zip"));
    }

    #[test]
    fn managed_runtime_version_sanitizing() {
        assert_eq!(sanitize_component("25.0.5.1-1"), "25.0.5.1-1");
        assert_eq!(sanitize_component("a/b:c"), "a_b_c");
    }
}
