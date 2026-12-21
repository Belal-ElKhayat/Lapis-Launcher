//! Quilt loader support via the Quilt meta API (same shape as Fabric).

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::Deserialize;

use crate::error::{LauncherError, Result};
use crate::http::{HttpBackend, HttpRequest};
use crate::loaders::LoaderVersionInfo;
use crate::versions::version_json::VersionJson;

pub const QUILT_META: &str = "https://meta.quiltmc.org/v3";

#[derive(Deserialize)]
struct LoaderListEntry {
    loader: LoaderEntry,
}

#[derive(Deserialize)]
struct LoaderEntry {
    version: String,
    #[serde(default)]
    stable: bool,
}

fn enc(s: &str) -> String {
    utf8_percent_encode(s, NON_ALPHANUMERIC).to_string()
}

pub async fn list_loader_versions(
    http: &dyn HttpBackend,
    game_version: &str,
) -> Result<Vec<LoaderVersionInfo>> {
    let url = format!("{QUILT_META}/versions/loader/{}", enc(game_version));
    let resp = http.send(HttpRequest::get(&url)).await?;
    if !resp.is_success() {
        return Err(LauncherError::HttpStatus {
            status: resp.status,
            url,
        });
    }
    let entries: Vec<LoaderListEntry> = resp.json()?;
    Ok(entries
        .into_iter()
        .map(|e| LoaderVersionInfo {
            // Quilt marks betas in the version string (e.g. 0.27.1-beta.1).
            stable: e.loader.stable || !e.loader.version.contains("beta"),
            version: e.loader.version,
        })
        .collect())
}

pub async fn fetch_profile(
    http: &dyn HttpBackend,
    game_version: &str,
    loader_version: &str,
) -> Result<VersionJson> {
    let url = format!(
        "{QUILT_META}/versions/loader/{}/{}/profile/json",
        enc(game_version),
        enc(loader_version)
    );
    let resp = http.send(HttpRequest::get(&url)).await?;
    if resp.status == 404 || resp.status == 400 {
        return Err(LauncherError::NotFound(format!(
            "Quilt loader {loader_version} is not available for Minecraft {game_version}."
        )));
    }
    if !resp.is_success() {
        return Err(LauncherError::HttpStatus {
            status: resp.status,
            url,
        });
    }
    let mut profile: VersionJson = resp.json()?;
    if profile.inherits_from.is_none() {
        profile.inherits_from = Some(game_version.to_string());
    }
    Ok(profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_quilt_profile_fixture() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/quilt_profile.json")).unwrap();
        assert_eq!(v.inherits_from.as_deref(), Some("1.21.1"));
        assert!(v.id.starts_with("quilt-loader-"));
        assert!(!v.libraries().is_empty());
    }
}
