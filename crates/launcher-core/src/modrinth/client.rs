//! Modrinth API v2 client with caching (SQLite) and rate-limit handling.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::json;

use crate::db::Database;
use crate::error::{LauncherError, Result};
use crate::http::{HttpRequest, SharedHttp};
use crate::modrinth::models::{Project, SearchResponse, Version, VersionFilesResponse};
use crate::time::now_unix;

pub const MODRINTH_API: &str = "https://api.modrinth.com/v2";

/// Cache lifetimes (seconds).
pub const TTL_SEARCH: i64 = 5 * 60;
pub const TTL_PROJECT: i64 = 15 * 60;
pub const TTL_VERSIONS: i64 = 5 * 60;
/// Never trust cached API data for longer than this, even offline.
pub const TTL_STALE_MAX: i64 = 24 * 60 * 60;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub query: String,
    pub project_type: String,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub category: Option<String>,
    pub index: String,
    pub offset: u32,
    pub limit: u32,
}

impl SearchQuery {
    pub fn facets(&self) -> Vec<Vec<String>> {
        let mut facets = Vec::new();
        if !self.project_type.is_empty() {
            facets.push(vec![format!("project_type:{}", self.project_type)]);
        }
        if let Some(v) = &self.game_version {
            if !v.is_empty() {
                facets.push(vec![format!("versions:{v}")]);
            }
        }
        if let Some(l) = &self.loader {
            if !l.is_empty() {
                facets.push(vec![format!("categories:{l}")]);
            }
        }
        if let Some(c) = &self.category {
            if !c.is_empty() && self.loader.as_deref() != Some(c.as_str()) {
                facets.push(vec![format!("categories:{c}")]);
            }
        }
        facets
    }
}

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

pub struct ModrinthClient {
    http: SharedHttp,
    base_url: String,
    db: Option<Arc<Database>>,
}

impl ModrinthClient {
    pub fn new(http: SharedHttp, db: Option<Arc<Database>>) -> Self {
        Self {
            http,
            base_url: MODRINTH_API.to_string(),
            db,
        }
    }

    /// Testing constructor with a custom base URL and no cache.
    pub fn with_base_url(http: SharedHttp, base_url: impl Into<String>) -> Self {
        Self {
            http,
            base_url: base_url.into(),
            db: None,
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    async fn send_with_retry(&self, req: HttpRequest) -> Result<crate::http::HttpResponse> {
        let mut attempt = 0;
        loop {
            let resp = self.http.send(req.clone()).await?;
            if resp.status == 429 && attempt < 2 {
                let wait = resp
                    .header("retry-after")
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(1 + attempt as u64)
                    .min(5);
                tracing::warn!(wait_secs = wait, "Modrinth rate limit; waiting");
                tokio::time::sleep(Duration::from_secs(wait)).await;
                attempt += 1;
                continue;
            }
            return Ok(resp);
        }
    }

    async fn get_cached<T: DeserializeOwned>(&self, path_and_query: &str, ttl: i64) -> Result<T> {
        let url = format!("{}{}", self.base_url, path_and_query);
        let cached = self
            .db
            .as_ref()
            .and_then(|db| db.cache_get(&url).ok().flatten());
        if let Some(c) = &cached {
            if now_unix() - c.fetched_at < ttl {
                if let Ok(value) = serde_json::from_str::<T>(&c.body) {
                    return Ok(value);
                }
            }
        }
        let mut req = HttpRequest::get(&url).header("Accept", "application/json");
        if let Some(c) = &cached {
            if let Some(etag) = &c.etag {
                req = req.header("If-None-Match", etag.clone());
            }
        }
        match self.send_with_retry(req).await {
            Ok(resp) if resp.status == 304 => {
                if let Some(c) = cached {
                    if let Some(db) = &self.db {
                        let _ = db.cache_put(&url, c.etag.as_deref(), now_unix(), &c.body);
                    }
                    return Ok(serde_json::from_str(&c.body)?);
                }
                Err(LauncherError::Network(
                    "unexpected HTTP 304 without cache".into(),
                ))
            }
            Ok(resp) if resp.is_success() => {
                if let Some(db) = &self.db {
                    let _ = db.cache_put(&url, resp.header("etag"), now_unix(), &resp.body);
                }
                Ok(serde_json::from_str(&resp.body)?)
            }
            Ok(resp) => Err(modrinth_status_error(resp.status, &url)),
            Err(e) => {
                // Offline: fall back to stale cache when available.
                if let Some(c) = cached {
                    if now_unix() - c.fetched_at < TTL_STALE_MAX {
                        tracing::warn!(error = %e, "Modrinth unreachable; using cached response");
                        return Ok(serde_json::from_str(&c.body)?);
                    }
                }
                Err(e)
            }
        }
    }

    /// Search projects. `query` is free text; `facets` restrict type, version,
    /// loader and category.
    pub async fn search(&self, query: &SearchQuery) -> Result<SearchResponse> {
        let facets = json!(query.facets()).to_string();
        let mut path = format!(
            "/search?query={}&index={}&offset={}&limit={}",
            enc(&query.query),
            enc(if query.index.is_empty() {
                "relevance"
            } else {
                &query.index
            }),
            query.offset,
            query.limit.clamp(1, 100)
        );
        if !query.facets().is_empty() {
            path.push_str(&format!("&facets={}", enc(&facets)));
        }
        self.get_cached(&path, TTL_SEARCH).await
    }

    /// Project details (description markdown, gallery, versions, ...).
    pub async fn project(&self, id_or_slug: &str) -> Result<Project> {
        let path = format!("/project/{}", enc(id_or_slug));
        self.get_cached(&path, TTL_PROJECT).await
    }

    /// Versions of a project, optionally filtered by loader and game version.
    pub async fn project_versions(
        &self,
        id_or_slug: &str,
        loaders: &[String],
        game_versions: &[String],
    ) -> Result<Vec<Version>> {
        let mut path = format!("/project/{}/version", enc(id_or_slug));
        let mut params = Vec::new();
        if !loaders.is_empty() {
            params.push(format!("loaders={}", enc(&json!(loaders).to_string())));
        }
        if !game_versions.is_empty() {
            params.push(format!(
                "game_versions={}",
                enc(&json!(game_versions).to_string())
            ));
        }
        if !params.is_empty() {
            path.push('?');
            path.push_str(&params.join("&"));
        }
        self.get_cached(&path, TTL_VERSIONS).await
    }

    /// One version by id.
    pub async fn version(&self, version_id: &str) -> Result<Version> {
        let path = format!("/version/{}", enc(version_id));
        self.get_cached(&path, TTL_PROJECT).await
    }

    /// Several versions by id (POST /versions).
    pub async fn versions(&self, ids: &[String]) -> Result<Vec<Version>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let url = format!("{}/versions", self.base_url);
        let resp = self
            .send_with_retry(
                HttpRequest::post_json(&url, &json!(ids)).header("Accept", "application/json"),
            )
            .await?;
        if !resp.is_success() {
            return Err(modrinth_status_error(resp.status, &url));
        }
        resp.json()
    }

    /// Look up versions by the SHA-1 hashes of their files.
    pub async fn version_files(&self, sha1_hashes: &[String]) -> Result<VersionFilesResponse> {
        if sha1_hashes.is_empty() {
            return Ok(HashMap::new());
        }
        let url = format!("{}/version_files", self.base_url);
        let body = json!({ "hashes": sha1_hashes, "algorithm": "sha1" });
        let resp = self
            .send_with_retry(
                HttpRequest::post_json(&url, &body).header("Accept", "application/json"),
            )
            .await?;
        if !resp.is_success() {
            return Err(modrinth_status_error(resp.status, &url));
        }
        resp.json()
    }
}

fn modrinth_status_error(status: u16, url: &str) -> LauncherError {
    match status {
        404 => LauncherError::NotFound(format!("Modrinth has no entry for this request ({url})")),
        429 => LauncherError::Network(
            "Modrinth is rate limiting requests. Wait a moment and try again.".into(),
        ),
        _ => LauncherError::HttpStatus {
            status,
            url: url.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facets_include_filters() {
        let q = SearchQuery {
            query: "sodium".into(),
            project_type: "mod".into(),
            game_version: Some("1.21.1".into()),
            loader: Some("fabric".into()),
            category: Some("optimization".into()),
            index: "downloads".into(),
            offset: 0,
            limit: 20,
        };
        let facets = q.facets();
        assert_eq!(facets.len(), 4);
        assert_eq!(facets[0], vec!["project_type:mod"]);
        assert_eq!(facets[1], vec!["versions:1.21.1"]);
        assert_eq!(facets[2], vec!["categories:fabric"]);
        assert_eq!(facets[3], vec!["categories:optimization"]);
    }

    #[test]
    fn facets_skip_duplicate_loader_category() {
        let q = SearchQuery {
            query: String::new(),
            project_type: "mod".into(),
            game_version: None,
            loader: Some("fabric".into()),
            category: Some("fabric".into()),
            index: String::new(),
            offset: 0,
            limit: 10,
        };
        let facets = q.facets();
        assert_eq!(facets.len(), 2);
    }

    #[test]
    fn encoding_is_url_safe() {
        let encoded = enc(r#"[["project_type:mod"]]"#);
        assert!(!encoded.contains('['));
        assert!(!encoded.contains('"'));
        assert!(!encoded.contains(' '));
    }
}
