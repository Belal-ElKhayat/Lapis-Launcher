//! Library resolution: turns version JSON `libraries` entries into concrete
//! files to download (classpath jars and native jars).

use std::collections::HashSet;

use super::rules::{evaluate_rules, Arch, OsName, RuleContext};
use super::version_json::{Artifact, ExtractRules, Library};
use crate::error::{LauncherError, Result};

pub const DEFAULT_MAVEN_URL: &str = "https://libraries.minecraft.net/";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LibraryKind {
    /// Goes on the `-cp` classpath.
    Classpath,
    /// A jar that only contains native binaries; extracted at launch.
    Native,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedLibrary {
    pub name: String,
    /// Maven coordinates path (`group/artifact/version/artifact-version.jar`).
    pub path: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub kind: LibraryKind,
    pub extract: Option<ExtractRules>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct DedupeKey {
    group: String,
    artifact: String,
    classifier: Option<String>,
}

/// Parse Maven coordinates into a relative repository path.
///
/// `group:artifact:version[:classifier][@extension]`
pub fn maven_to_path(coords: &str) -> Result<String> {
    let (coords, ext) = match coords.split_once('@') {
        Some((c, e)) if !e.is_empty() => (c, e),
        _ => (coords, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 || parts.len() > 4 {
        return Err(LauncherError::InvalidInput(format!(
            "invalid Maven coordinates: {coords}"
        )));
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let classifier = parts.get(3).copied();
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return Err(LauncherError::InvalidInput(format!(
            "invalid Maven coordinates: {coords}"
        )));
    }
    let group_path = group.replace('.', "/");
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Ok(format!("{group_path}/{artifact}/{version}/{file}"))
}

fn split_key(coords: &str) -> DedupeKey {
    let coords = coords.split('@').next().unwrap_or(coords);
    let parts: Vec<&str> = coords.split(':').collect();
    DedupeKey {
        group: parts.first().copied().unwrap_or_default().to_string(),
        artifact: parts.get(1).copied().unwrap_or_default().to_string(),
        classifier: parts.get(3).map(|s| s.to_string()),
    }
}

fn legacy_os_key(os: OsName) -> &'static str {
    match os {
        OsName::Windows => "windows",
        OsName::MacOs => "osx",
        OsName::Linux => "linux",
    }
}

/// Resolve libraries for a rule context.
///
/// - Libraries whose rules do not match are skipped.
/// - Duplicate `group:artifact[:classifier]` entries keep the first one
///   (the merged version JSON lists child libraries before parent libraries,
///   so loader overrides win).
/// - Both legacy `natives` + `downloads.classifiers` and the modern
///   "natives as a normal library with a `natives-*` classifier" style are
///   supported. Legacy natives are extracted at launch; modern natives stay on
///   the classpath because their DLLs are nested by platform/arch
///   (`windows/x64/...`) and LWJGL extracts them itself.
pub fn resolve_libraries(libs: &[Library], ctx: &RuleContext) -> Vec<ResolvedLibrary> {
    let mut out = Vec::new();
    let mut seen: HashSet<DedupeKey> = HashSet::new();

    for lib in libs {
        if let Some(rules) = &lib.rules {
            if !evaluate_rules(rules, ctx) {
                continue;
            }
        }

        if let Some(downloads) = &lib.downloads {
            if let Some(natives_map) = &lib.natives {
                let os_key = legacy_os_key(ctx.os);
                let Some(classifier) = natives_map.get(os_key) else {
                    continue;
                };
                // 32-bit / arm64 variants use keys like `natives-windows-32`.
                let classifier = {
                    let suffix = match ctx.arch {
                        Arch::X86 => Some("-32"),
                        Arch::Arm64 => Some("-arm64"),
                        Arch::X86_64 => None,
                    };
                    match suffix.and_then(|s| natives_map.get(&format!("{os_key}{s}"))) {
                        Some(special) => special.clone(),
                        None => classifier.clone(),
                    }
                };
                let Some(artifact) = downloads
                    .classifiers
                    .as_ref()
                    .and_then(|c| c.get(&classifier))
                else {
                    continue;
                };
                if artifact.url.is_empty() {
                    continue;
                }
                let Ok(path) = maven_path_with_classifier(&lib.name, &classifier) else {
                    continue;
                };
                let key = split_key(&format!("{}:{}", lib.name, classifier));
                if !seen.insert(key) {
                    continue;
                }
                out.push(ResolvedLibrary {
                    name: format!("{}:{}", lib.name, classifier),
                    path: artifact.path.clone().unwrap_or(path),
                    url: artifact.url.clone(),
                    sha1: artifact.sha1.clone(),
                    size: artifact.size,
                    kind: LibraryKind::Native,
                    extract: lib.extract.clone(),
                });
                continue;
            }

            if let Some(artifact) = &downloads.artifact {
                // Some loader entries have an empty URL; the jar is produced
                // locally by the installer (Forge/NeoForge processors). It is
                // still kept: it belongs on the classpath, just not in the
                // download list.
                let Ok(path) = maven_to_path(&lib.name) else {
                    continue;
                };
                let key = split_key(&lib.name);
                if !seen.insert(key) {
                    continue;
                }
                out.push(ResolvedLibrary {
                    name: lib.name.clone(),
                    path: artifact.path.clone().unwrap_or(path),
                    url: artifact.url.clone(),
                    sha1: artifact.sha1.clone(),
                    size: artifact.size,
                    kind: LibraryKind::Classpath,
                    extract: lib.extract.clone(),
                });
            }
            continue;
        }

        // No `downloads` block: build the URL from the Maven coordinates and
        // the library's repository root (Fabric / Quilt / Forge style).
        if lib.name.split(':').count() < 3 {
            continue;
        }
        let Ok(path) = maven_to_path(&lib.name) else {
            continue;
        };
        let base = lib.url.as_deref().unwrap_or(DEFAULT_MAVEN_URL);
        if base.is_empty() {
            continue;
        }
        let key = split_key(&lib.name);
        if !seen.insert(key) {
            continue;
        }
        let url = format!("{}/{}", base.trim_end_matches('/'), path);
        out.push(ResolvedLibrary {
            name: lib.name.clone(),
            path,
            url,
            sha1: lib.sha1.clone(),
            size: lib.size,
            kind: LibraryKind::Classpath,
            extract: lib.extract.clone(),
        });
    }
    out
}

fn maven_path_with_classifier(coords: &str, classifier: &str) -> Result<String> {
    let (base, ext) = match coords.split_once('@') {
        Some((c, e)) if !e.is_empty() => (c, e),
        _ => (coords, "jar"),
    };
    let with_classifier = if base.split(':').count() == 3 {
        format!("{base}:{classifier}@{ext}")
    } else {
        format!("{base}@{ext}")
    };
    maven_to_path(&with_classifier)
}

#[allow(dead_code)]
fn _artifact_is_unused(_: &Artifact) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::version_json::VersionJson;

    #[test]
    fn maven_paths() {
        assert_eq!(
            maven_to_path("org.ow2.asm:asm:9.7.1").unwrap(),
            "org/ow2/asm/asm/9.7.1/asm-9.7.1.jar"
        );
        assert_eq!(
            maven_to_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
        assert_eq!(
            maven_to_path("net.minecraft:client:1.20.4@zip").unwrap(),
            "net/minecraft/client/1.20.4/client-1.20.4.zip"
        );
        assert!(maven_to_path("bad").is_err());
        assert!(maven_to_path("a:b").is_err());
        assert!(maven_to_path("a:b:c:d:e").is_err());
    }

    fn ctx_windows() -> RuleContext {
        RuleContext::new(OsName::Windows, Arch::X86_64, "10.0.26100")
    }
    fn ctx_linux() -> RuleContext {
        RuleContext::new(OsName::Linux, Arch::X86_64, "6.8")
    }

    #[test]
    fn resolves_modern_fixture_for_windows_and_linux() {
        let raw = include_str!("../../tests/fixtures/version_latest.json");
        let v = VersionJson::parse(raw).unwrap();
        let win = resolve_libraries(v.libraries(), &ctx_windows());
        let linux = resolve_libraries(v.libraries(), &ctx_linux());
        assert!(!win.is_empty());
        assert!(!linux.is_empty());
        // macOS-only libraries must not appear on Windows or Linux
        assert!(win.iter().all(|l| !l.name.contains("java-objc-bridge")));
        assert!(linux.iter().all(|l| !l.name.contains("java-objc-bridge")));
        // natives for the *other* OS are filtered out by rules / classifier
        assert!(win.iter().all(|l| !l.name.ends_with(":natives-linux")));
        assert!(linux.iter().all(|l| !l.name.ends_with(":natives-windows")));
        // Modern natives stay on the classpath: their DLLs are nested by
        // platform/arch and LWJGL extracts them itself.
        assert!(win
            .iter()
            .any(|l| l.kind == LibraryKind::Classpath && l.name.ends_with(":natives-windows")));
        assert!(linux
            .iter()
            .any(|l| l.kind == LibraryKind::Classpath && l.name.ends_with(":natives-linux")));
        assert!(!win.iter().any(|l| l.kind == LibraryKind::Native));
        assert!(!linux.iter().any(|l| l.kind == LibraryKind::Native));
        // Classpath entries have real URLs and unique paths
        let mut paths = HashSet::new();
        for l in &win {
            assert!(l.url.starts_with("https://"), "bad url {}", l.url);
            assert!(paths.insert(l.path.clone()), "duplicate path {}", l.path);
        }
    }

    #[test]
    fn resolves_legacy_natives_and_classifiers() {
        let raw = include_str!("../../tests/fixtures/version_1_8_9.json");
        let v = VersionJson::parse(raw).unwrap();
        let win = resolve_libraries(v.libraries(), &ctx_windows());
        let natives: Vec<_> = win
            .iter()
            .filter(|l| l.kind == LibraryKind::Native)
            .collect();
        assert!(!natives.is_empty());
        assert!(natives
            .iter()
            .all(|l| l.path.contains("natives-windows") && l.path.ends_with(".jar")));
        assert!(natives.iter().any(|l| l.extract.is_some()));
        // lwjgl-platform has only classifiers → no classpath artifact
        assert!(!win.iter().any(|l| l.kind == LibraryKind::Classpath
            && l.name.starts_with("org.lwjgl.lwjgl:lwjgl-platform")));
        // Every classpath jar is unique by group:artifact
        let mut seen = HashSet::new();
        for l in win.iter().filter(|l| l.kind == LibraryKind::Classpath) {
            assert!(seen.insert(l.name.clone()));
        }
    }

    #[test]
    fn resolves_fabric_maven_style() {
        let raw = include_str!("../../tests/fixtures/fabric_profile.json");
        let v = VersionJson::parse(raw).unwrap();
        let libs = resolve_libraries(v.libraries(), &ctx_linux());
        assert_eq!(libs.len(), v.libraries().len());
        assert!(libs[0].url.starts_with("https://maven.fabricmc.net/"));
        assert!(libs[0].sha1.is_some());
        assert_eq!(libs[0].kind, LibraryKind::Classpath);
    }

    #[test]
    fn modern_natives_stay_on_the_classpath() {
        // Regression: extracting these into a flat folder cannot work because
        // the DLL lives at windows/x64/org/lwjgl/lwjgl.dll inside the jar.
        let libs: Vec<Library> = serde_json::from_str(
            r#"[{"name":"org.lwjgl:lwjgl:3.4.3:natives-windows","downloads":{"artifact":{"path":"org/lwjgl/lwjgl/3.4.3/lwjgl-3.4.3-natives-windows.jar","url":"https://libraries.minecraft.net/org/lwjgl/lwjgl/3.4.3/lwjgl-3.4.3-natives-windows.jar","sha1":"x","size":1}}}]"#,
        )
        .unwrap();
        let resolved = resolve_libraries(&libs, &ctx_windows());
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].kind, LibraryKind::Classpath);
    }

    #[test]
    fn duplicate_keeps_first_child_entry() {
        let libs: Vec<Library> = serde_json::from_str(
            r#"[
                {"name":"org.ow2.asm:asm:9.7","url":"https://maven.fabricmc.net/"},
                {"name":"org.ow2.asm:asm:9.6","url":"https://libraries.minecraft.net/"}
            ]"#,
        )
        .unwrap();
        let resolved = resolve_libraries(&libs, &ctx_linux());
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].name, "org.ow2.asm:asm:9.7");
    }

    #[test]
    fn keeps_empty_url_artifact_without_url() {
        let libs: Vec<Library> = serde_json::from_str(
            r#"[{"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","sha1":"x","size":1,"url":""}}}]"#,
        )
        .unwrap();
        let resolved = resolve_libraries(&libs, &ctx_linux());
        assert_eq!(resolved.len(), 1);
        assert!(resolved[0].url.is_empty());
        assert_eq!(resolved[0].kind, LibraryKind::Classpath);
    }
}
