//! Asset index model and legacy asset layouts.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;

pub const RESOURCE_BASE_URL: &str = "https://resources.download.minecraft.net";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct AssetIndexFile {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
    /// Pre-1.7 layout: assets are referenced by their logical name.
    #[serde(default)]
    pub virtual_: bool,
    /// Pre-1.6 layout: assets must be copied next to the game into `resources/`.
    #[serde(default, rename = "map_to_resources")]
    pub map_to_resources: bool,
}

/// Raw JSON shape of an asset index. (Serde does not map `"virtual"` to
/// `virtual_` automatically, so we parse into this helper.)
#[derive(Deserialize)]
struct RawAssetIndex {
    #[serde(default)]
    objects: HashMap<String, AssetObject>,
    #[serde(default)]
    #[serde(rename = "virtual")]
    virtual_flag: bool,
    #[serde(default)]
    map_to_resources: bool,
}

impl AssetIndexFile {
    pub fn parse(text: &str) -> Result<Self> {
        let raw: RawAssetIndex = serde_json::from_str(text)?;
        Ok(Self {
            objects: raw.objects,
            virtual_: raw.virtual_flag,
            map_to_resources: raw.map_to_resources,
        })
    }

    /// Unique objects (by hash) with their resource URL and relative object path.
    pub fn unique_objects(&self) -> Vec<(&AssetObject, String)> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for obj in self.objects.values() {
            if seen.insert(obj.hash.as_str()) {
                out.push((obj, object_url(&obj.hash)));
            }
        }
        out
    }

    /// True when this index needs a legacy per-name layout.
    pub fn needs_legacy_layout(&self) -> bool {
        self.virtual_ || self.map_to_resources
    }
}

/// Relative object path: `<first two hex chars>/<hash>`.
pub fn object_rel_path(hash: &str) -> String {
    let prefix = hash.get(..2).unwrap_or("00");
    format!("{prefix}/{hash}")
}

/// URL on the Mojang resource CDN.
pub fn object_url(hash: &str) -> String {
    format!("{RESOURCE_BASE_URL}/{}", object_rel_path(hash))
}

/// Copy (or hard-link when possible) legacy assets from `objects_dir` into
/// `dest` using their logical names. Used for `virtual` and
/// `map_to_resources` indexes.
pub fn materialize_legacy_assets(
    index: &AssetIndexFile,
    objects_dir: &Path,
    dest: &Path,
) -> Result<usize> {
    std::fs::create_dir_all(dest)?;
    let mut count = 0;
    for (name, obj) in &index.objects {
        let src = objects_dir.join(object_rel_path(&obj.hash));
        if !src.exists() {
            continue;
        }
        let target = crate::paths::safe_join(dest, name)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if target.exists() {
            count += 1;
            continue;
        }
        if std::fs::hard_link(&src, &target).is_err() {
            std::fs::copy(&src, &target)?;
        }
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_index() {
        let raw = r#"{
            "objects": {
                "minecraft/sounds/a.ogg": {"hash": "abcdef0123456789abcdef0123456789abcdef01", "size": 10},
                "minecraft/sounds/b.ogg": {"hash": "abcdef0123456789abcdef0123456789abcdef01", "size": 10},
                "minecraft/lang/en_us.json": {"hash": "1234567890abcdef1234567890abcdef12345678", "size": 20}
            }
        }"#;
        let index = AssetIndexFile::parse(raw).unwrap();
        assert_eq!(index.objects.len(), 3);
        assert_eq!(index.unique_objects().len(), 2);
        assert!(!index.needs_legacy_layout());
        assert_eq!(
            object_url("abcdef0123456789abcdef0123456789abcdef01"),
            "https://resources.download.minecraft.net/ab/abcdef0123456789abcdef0123456789abcdef01"
        );
    }

    #[test]
    fn parses_legacy_flags() {
        let raw = r#"{"objects": {}, "virtual": true, "map_to_resources": true}"#;
        let index = AssetIndexFile::parse(raw).unwrap();
        assert!(index.virtual_);
        assert!(index.map_to_resources);
        assert!(index.needs_legacy_layout());
    }

    #[test]
    fn materializes_legacy_layout() {
        let dir = tempfile::tempdir().unwrap();
        let objects = dir.path().join("objects");
        let dest = dir.path().join("resources");
        let hash = "abcdef0123456789abcdef0123456789abcdef01";
        std::fs::create_dir_all(objects.join("ab")).unwrap();
        std::fs::write(objects.join("ab").join(hash), b"hello").unwrap();
        let raw = format!(
            r#"{{"virtual": true, "objects": {{"sound/test.ogg": {{"hash": "{hash}", "size": 5}}}}}}"#
        );
        let index = AssetIndexFile::parse(&raw).unwrap();
        let n = materialize_legacy_assets(&index, &objects, &dest).unwrap();
        assert_eq!(n, 1);
        assert_eq!(
            std::fs::read(dest.join("sound/test.ogg")).unwrap(),
            b"hello"
        );
        // Second run is idempotent
        assert_eq!(
            materialize_legacy_assets(&index, &objects, &dest).unwrap(),
            1
        );
        assert!(materialize_legacy_assets(&index, &objects, &dest).is_ok());
    }
}
