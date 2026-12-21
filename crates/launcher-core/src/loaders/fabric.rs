//! Fabric loader support via the Fabric meta API.
//!
//! The meta API returns ready-made version JSON profiles (with
//! `inheritsFrom`), so installing is: fetch the profile, save it into the
//! shared versions folder, and record its id on the instance.

use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::Deserialize;

use crate::error::{LauncherError, Result};
use crate::http::{HttpBackend, HttpRequest};
use crate::loaders::LoaderVersionInfo;
use crate::versions::version_json::VersionJson;

pub const FABRIC_META: &str = "https://meta.fabricmc.net/v2";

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

/// List Fabric loader versions for a Minecraft version (newest first as the
/// API returns them, stable entries flagged).
pub async fn list_loader_versions(
    http: &dyn HttpBackend,
    game_version: &str,
) -> Result<Vec<LoaderVersionInfo>> {
    let url = format!("{FABRIC_META}/versions/loader/{}", enc(game_version));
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
            version: e.loader.version,
            stable: e.loader.stable,
        })
        .collect())
}

/// Fetch the Fabric profile JSON for a specific loader version.
pub async fn fetch_profile(
    http: &dyn HttpBackend,
    game_version: &str,
    loader_version: &str,
) -> Result<VersionJson> {
    let url = format!(
        "{FABRIC_META}/versions/loader/{}/{}/profile/json",
        enc(game_version),
        enc(loader_version)
    );
    let resp = http.send(HttpRequest::get(&url)).await?;
    if resp.status == 404 || resp.status == 400 {
        return Err(LauncherError::NotFound(format!(
            "Fabric loader {loader_version} is not available for Minecraft {game_version}."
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
    fn parses_loader_list_fixture() {
        let raw = include_str!("../../tests/fixtures/fabric_loader_list.json");
        let entries: Vec<LoaderListEntry> = serde_json::from_str(raw).unwrap();
        assert!(!entries.is_empty());
        assert!(entries.iter().any(|e| e.loader.stable));
        assert!(!entries[0].loader.version.is_empty());
    }

    #[test]
    fn parses_profile_fixture() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/fabric_profile.json")).unwrap();
        assert_eq!(v.inherits_from.as_deref(), Some("1.21.1"));
        assert!(v.id.starts_with("fabric-loader-"));
        assert!(!v.libraries().is_empty());
    }
}
