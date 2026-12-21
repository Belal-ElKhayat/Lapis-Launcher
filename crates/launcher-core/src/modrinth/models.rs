//! Modrinth API v2 data models. All fields are optional/defaulted so new
//! fields added by Modrinth never break parsing.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SearchResponse {
    #[serde(default)]
    pub hits: Vec<SearchHit>,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub total_hits: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SearchHit {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub organization: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub display_categories: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub date_created: Option<String>,
    #[serde(default)]
    pub date_modified: Option<String>,
    #[serde(default)]
    pub latest_version: Option<String>,
    #[serde(default)]
    pub license: Option<serde_json::Value>,
    #[serde(default)]
    pub gallery: Vec<serde_json::Value>,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub client_side: Option<String>,
    #[serde(default)]
    pub server_side: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct License {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct GalleryImage {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Project {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// Markdown body. Must be sanitized before rendering in the UI.
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub published: Option<String>,
    #[serde(default)]
    pub updated: Option<String>,
    #[serde(default)]
    pub license: Option<License>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub additional_categories: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub discord_url: Option<String>,
    #[serde(default)]
    pub gallery: Vec<GalleryImage>,
    #[serde(default)]
    pub color: Option<u32>,
    #[serde(default)]
    pub client_side: Option<String>,
    #[serde(default)]
    pub server_side: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct VersionHashes {
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub sha512: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct VersionFile {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub hashes: VersionHashes,
    #[serde(default)]
    pub file_type: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub file_name: Option<String>,
    /// "required", "optional", "incompatible" or "embedded".
    #[serde(default)]
    pub dependency_type: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Version {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version_number: String,
    #[serde(default)]
    pub changelog: Option<String>,
    #[serde(default)]
    pub date_published: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub status: Option<String>,
}

impl Version {
    /// The file to install: the primary file, or the first one.
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files
            .iter()
            .find(|f| f.primary)
            .or_else(|| self.files.first())
    }
}

/// Result of `POST /version_files`.
pub type VersionFilesResponse = HashMap<String, Version>;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ProjectVersionsResponse(pub Vec<Version>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_search_fixture() {
        let resp: SearchResponse =
            serde_json::from_str(include_str!("../../tests/fixtures/modrinth_search.json"))
                .unwrap();
        assert_eq!(resp.hits.len(), 5);
        assert!(resp.total_hits >= resp.hits.len() as u32);
        let sodium = resp.hits.iter().find(|h| h.slug == "sodium").unwrap();
        assert_eq!(sodium.project_id, "AANobbMI");
        assert_eq!(sodium.project_type, "mod");
        assert!(sodium
            .icon_url
            .as_deref()
            .unwrap()
            .starts_with("https://cdn.modrinth.com/"));
        assert!(sodium.downloads > 0);
        assert!(!sodium.versions.is_empty());
    }

    #[test]
    fn parses_project_fixture() {
        let p: Project =
            serde_json::from_str(include_str!("../../tests/fixtures/modrinth_project.json"))
                .unwrap();
        assert_eq!(p.id, "AANobbMI");
        assert_eq!(p.slug, "sodium");
        assert!(!p.body.is_empty());
        assert!(!p.gallery.is_empty());
        assert!(p.gallery[0].url.starts_with("https://"));
        assert!(p.license.is_some());
        assert!(p.game_versions.contains(&"1.21.1".to_string()));
        assert!(p.loaders.contains(&"fabric".to_string()));
    }

    #[test]
    fn parses_versions_fixture() {
        let versions: Vec<Version> =
            serde_json::from_str(include_str!("../../tests/fixtures/modrinth_versions.json"))
                .unwrap();
        assert!(!versions.is_empty());
        let v = &versions[0];
        assert_eq!(v.project_id, "AANobbMI");
        assert!(v.game_versions.contains(&"1.21.1".to_string()));
        assert!(v.loaders.contains(&"fabric".to_string()));
        let file = v.primary_file().unwrap();
        assert!(file.url.starts_with("https://cdn.modrinth.com/"));
        assert_eq!(file.hashes.sha1.len(), 40);
        assert_eq!(file.hashes.sha512.len(), 128);
        assert!(file.primary);
        assert!(file.size > 0);
    }

    #[test]
    fn tolerates_unknown_and_missing_fields() {
        let v: Version = serde_json::from_str(r#"{"id":"x","future_field":{"a":1}}"#).unwrap();
        assert_eq!(v.id, "x");
        assert!(v.files.is_empty());
        assert!(v.primary_file().is_none());
        let hit: SearchHit =
            serde_json::from_str(r#"{"project_id":"a","brand_new":true}"#).unwrap();
        assert_eq!(hit.project_id, "a");
        assert_eq!(hit.title, "");
    }

    #[test]
    fn dependencies_parse() {
        let v: Version = serde_json::from_str(
            r#"{"id":"v1","dependencies":[{"version_id":null,"project_id":"P1","file_name":null,"dependency_type":"required"},{"version_id":"V2","project_id":"P2","dependency_type":"optional"}]}"#,
        )
        .unwrap();
        assert_eq!(v.dependencies.len(), 2);
        assert_eq!(v.dependencies[0].dependency_type, "required");
        assert_eq!(v.dependencies[1].version_id.as_deref(), Some("V2"));
    }
}
