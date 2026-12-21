//! Mojang version manifest with ETag caching and offline fallback.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};
use crate::http::{HttpBackend, HttpRequest};
use crate::time::{now_unix, unix_to_rfc3339};

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// How long a cached manifest is considered fresh.
pub const MANIFEST_MAX_AGE_SECS: i64 = 30 * 60;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(rename = "releaseTime", default)]
    pub release_time: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(rename = "complianceLevel", default)]
    pub compliance_level: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
}

impl VersionManifest {
    pub fn find(&self, id: &str) -> Option<&VersionSummary> {
        self.versions.iter().find(|v| v.id == id)
    }

    /// Releases, newest first (as in the manifest).
    pub fn releases(&self) -> impl Iterator<Item = &VersionSummary> {
        self.versions.iter().filter(|v| v.kind == "release")
    }

    /// Releases and snapshots only (hides old alpha/beta and "old_beta" entries).
    pub fn playable(&self, include_snapshots: bool) -> Vec<&VersionSummary> {
        self.versions
            .iter()
            .filter(|v| v.kind == "release" || (include_snapshots && v.kind == "snapshot"))
            .collect()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
struct CacheMeta {
    etag: Option<String>,
    fetched_at: i64,
}

/// Fetches and caches the version manifest on disk.
pub struct VersionManifestService {
    http: Arc<dyn HttpBackend>,
    cache_dir: PathBuf,
}

impl VersionManifestService {
    pub fn new(http: Arc<dyn HttpBackend>, cache_dir: PathBuf) -> Self {
        Self { http, cache_dir }
    }

    fn cache_file(&self) -> PathBuf {
        self.cache_dir.join("version_manifest_v2.json")
    }

    fn meta_file(&self) -> PathBuf {
        self.cache_dir.join("version_manifest_v2.meta.json")
    }

    fn read_cache(&self) -> Option<(VersionManifest, CacheMeta)> {
        let body = std::fs::read_to_string(self.cache_file()).ok()?;
        let manifest: VersionManifest = serde_json::from_str(&body).ok()?;
        let meta: CacheMeta = std::fs::read_to_string(self.meta_file())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Some((manifest, meta))
    }

    fn write_cache(&self, body: &str, meta: &CacheMeta) -> Result<()> {
        std::fs::create_dir_all(&self.cache_dir)?;
        std::fs::write(self.cache_file(), body)?;
        std::fs::write(self.meta_file(), serde_json::to_string(meta)?)?;
        Ok(())
    }

    /// Read only the cached manifest (no network).
    pub fn cached(&self) -> Option<VersionManifest> {
        self.read_cache().map(|(m, _)| m)
    }

    /// Get the manifest. Uses the cache when fresh, revalidates with ETag
    /// otherwise, and falls back to stale cache when offline.
    pub async fn get(&self, force_refresh: bool) -> Result<VersionManifest> {
        let cached = self.read_cache();
        if !force_refresh {
            if let Some((manifest, meta)) = &cached {
                if now_unix() - meta.fetched_at < MANIFEST_MAX_AGE_SECS {
                    return Ok(manifest.clone());
                }
            }
        }
        let mut req = HttpRequest::get(VERSION_MANIFEST_URL);
        if let Some((_, meta)) = &cached {
            if let Some(etag) = &meta.etag {
                req = req.header("If-None-Match", etag.clone());
            }
        }
        match self.http.send(req).await {
            Ok(resp) if resp.status == 304 => {
                if let Some((manifest, mut meta)) = cached {
                    meta.fetched_at = now_unix();
                    let body = std::fs::read_to_string(self.cache_file()).unwrap_or_default();
                    let _ = self.write_cache(&body, &meta);
                    Ok(manifest)
                } else {
                    // 304 without cache: retry unconditionally.
                    let resp = self
                        .http
                        .send(HttpRequest::get(VERSION_MANIFEST_URL))
                        .await?;
                    self.parse_and_cache(&resp)
                }
            }
            Ok(resp) if resp.is_success() => self.parse_and_cache(&resp),
            Ok(resp) => match cached {
                Some((manifest, _)) => {
                    tracing::warn!(
                        status = resp.status,
                        "version manifest request failed, using cached manifest"
                    );
                    Ok(manifest)
                }
                None => Err(LauncherError::HttpStatus {
                    status: resp.status,
                    url: VERSION_MANIFEST_URL.to_string(),
                }),
            },
            Err(e) => match cached {
                Some((manifest, _)) => {
                    tracing::warn!(error = %e, "offline: using cached version manifest");
                    Ok(manifest)
                }
                None => Err(e),
            },
        }
    }

    fn parse_and_cache(&self, resp: &crate::http::HttpResponse) -> Result<VersionManifest> {
        let manifest: VersionManifest = serde_json::from_str(&resp.body)?;
        let meta = CacheMeta {
            etag: resp.header("etag").map(str::to_string),
            fetched_at: now_unix(),
        };
        if let Err(e) = self.write_cache(&resp.body, &meta) {
            tracing::warn!(error = %e, "could not write manifest cache");
        }
        Ok(manifest)
    }
}

/// Human-friendly last-updated label for cached data.
pub fn fetched_label(fetched_at: i64) -> String {
    unix_to_rfc3339(fetched_at)
}

/// Check whether `path` exists, for callers that want to avoid a network hit.
pub fn cache_exists(dir: &Path) -> bool {
    dir.join("version_manifest_v2.json").exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_parses_fixture() {
        let raw = include_str!("../../tests/fixtures/version_manifest_v2.json");
        let manifest: VersionManifest = serde_json::from_str(raw).unwrap();
        assert!(!manifest.latest.release.is_empty());
        assert!(manifest.find(&manifest.latest.release).is_some());
        assert!(manifest.find("1.8.9").is_some());
        let releases: Vec<_> = manifest.releases().collect();
        assert!(!releases.is_empty());
        assert!(releases.iter().all(|v| v.kind == "release"));
        assert!(manifest.playable(false).iter().all(|v| v.kind == "release"));
    }

    #[test]
    fn playable_hides_old_versions() {
        let manifest = VersionManifest {
            latest: LatestVersions {
                release: "1.21".into(),
                snapshot: "24w01a".into(),
            },
            versions: vec![
                VersionSummary {
                    id: "24w01a".into(),
                    kind: "snapshot".into(),
                    url: String::new(),
                    time: None,
                    release_time: None,
                    sha1: None,
                    compliance_level: None,
                },
                VersionSummary {
                    id: "1.21".into(),
                    kind: "release".into(),
                    url: String::new(),
                    time: None,
                    release_time: None,
                    sha1: None,
                    compliance_level: None,
                },
                VersionSummary {
                    id: "b1.7.3".into(),
                    kind: "old_beta".into(),
                    url: String::new(),
                    time: None,
                    release_time: None,
                    sha1: None,
                    compliance_level: None,
                },
            ],
        };
        assert_eq!(manifest.playable(false).len(), 1);
        assert_eq!(manifest.playable(true).len(), 2);
    }
}
