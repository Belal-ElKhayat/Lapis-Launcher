//! Detect installed Java runtimes and choose a suitable one.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::versions::rules::{current_arch, current_os, Arch, OsName};
use crate::versions::version_json::VersionJson;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstall {
    /// Path to the `java` / `java.exe` executable.
    pub path: PathBuf,
    pub major: u32,
    pub version: String,
    pub arch: Option<Arch>,
    pub vendor: Option<String>,
    /// "JAVA_HOME", "PATH", "registry", "common-dirs", "managed", "custom".
    pub source: String,
    /// True for runtimes downloaded by the launcher.
    pub managed: bool,
}

/// Parse `java -version` output. Returns (version string, major).
pub fn parse_java_version_output(output: &str) -> Option<(String, u32)> {
    let re = regex::Regex::new(r#"(?:version|openjdk|runtime)\s+"([^"]+)""#).ok()?;
    let caps = re.captures(output)?;
    let version = caps.get(1)?.as_str().to_string();
    let major = major_from_version_string(&version)?;
    Some((version, major))
}

/// "1.8.0_392" → 8, "17.0.9" → 17, "25" → 25, "21-ea" → 21.
pub fn major_from_version_string(version: &str) -> Option<u32> {
    let v = version.trim();
    let mut parts = v.split(['.', '-', '_', '+']);
    let first = parts.next()?;
    let first_num: u32 = first
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()?;
    if first_num == 1 {
        let second = parts.next()?;
        second.parse::<u32>().ok()
    } else if first_num >= 2 {
        Some(first_num)
    } else {
        None
    }
}

/// Read a JDK/JRE `release` file (next to `bin/`).
pub fn read_release_file(home: &Path) -> Option<(String, u32, Option<String>, Option<Arch>)> {
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let mut version = None;
    let mut vendor = None;
    let mut arch = None;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().trim_matches('"').to_string();
        match key.trim() {
            "JAVA_VERSION" => version = Some(value),
            "IMPLEMENTOR" => vendor = Some(value),
            "OS_ARCH" => arch = Arch::from_str_loose(&value.to_ascii_lowercase()),
            _ => {}
        }
    }
    let version = version?;
    let major = major_from_version_string(&version)?;
    Some((version, major, vendor, arch))
}

/// Inspect a `java` executable: prefer the `release` file next to it, fall
/// back to running `java -version`.
pub fn probe_java(java_exe: &Path, source: &str, managed: bool) -> Option<JavaInstall> {
    if !java_exe.is_file() {
        return None;
    }
    let home = java_exe.parent()?.parent()?;
    if let Some((version, major, vendor, arch)) = read_release_file(home) {
        return Some(JavaInstall {
            path: java_exe.to_path_buf(),
            major,
            version,
            arch,
            vendor,
            source: source.to_string(),
            managed,
        });
    }
    let output = Command::new(java_exe).arg("-version").output().ok()?;
    let mut text = String::from_utf8_lossy(&output.stderr).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stdout));
    let (version, major) = parse_java_version_output(&text)?;
    let vendor = if text.contains("Temurin") || text.contains("Adoptium") {
        Some("Eclipse Adoptium".to_string())
    } else if text.contains("Microsoft") {
        Some("Microsoft".to_string())
    } else if text.contains("OpenJDK") {
        Some("OpenJDK".to_string())
    } else {
        None
    };
    Some(JavaInstall {
        path: java_exe.to_path_buf(),
        major,
        version,
        arch: None,
        vendor,
        source: source.to_string(),
        managed,
    })
}

fn java_exe_name() -> String {
    format!("java{}", current_os().exe_suffix())
}

#[cfg(windows)]
fn registry_java_homes() -> Vec<PathBuf> {
    let mut homes = Vec::new();
    let queries: [(&str, &str); 3] = [
        (r"HKLM\SOFTWARE\JavaSoft\JDK", "JavaHome"),
        (
            r"HKLM\SOFTWARE\JavaSoft\Java Runtime Environment",
            "JavaHome",
        ),
        (r"HKLM\SOFTWARE\Eclipse Adoptium", "Path"),
    ];
    for (key, value) in queries {
        let Ok(out) = Command::new("reg")
            .args(["query", key, "/s", "/v", value])
            .output()
        else {
            continue;
        };
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            if let Some(idx) = line.find("REG_SZ") {
                let home = line[idx + 6..].trim();
                if !home.is_empty() {
                    homes.push(PathBuf::from(home));
                }
            }
        }
    }
    homes
}

#[cfg(not(windows))]
fn registry_java_homes() -> Vec<PathBuf> {
    Vec::new()
}

fn common_java_homes() -> Vec<(PathBuf, &'static str)> {
    let mut out = Vec::new();
    let mut push_glob = |base: PathBuf, marker: &'static str, exe_rel: &str| {
        let Ok(entries) = std::fs::read_dir(&base) else {
            return;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if dir.is_dir() {
                let exe = dir.join(exe_rel);
                if exe.is_file() {
                    out.push((exe, marker));
                }
            }
        }
    };
    match current_os() {
        OsName::Windows => {
            let roots = [
                r"C:\Program Files\Java",
                r"C:\Program Files\Eclipse Adoptium",
                r"C:\Program Files\Eclipse Foundation",
                r"C:\Program Files\AdoptOpenJDK",
                r"C:\Program Files\Microsoft",
                r"C:\Program Files\Zulu",
                r"C:\Program Files\BellSoft",
                r"C:\Program Files\Amazon Corretto",
                r"C:\Program Files (x86)\Java",
            ];
            let exe = java_exe_name();
            for root in roots {
                let base = PathBuf::from(root);
                push_glob(base.clone(), "common-dirs", &format!("bin/{exe}"));
                // Some vendors nest one more level (e.g. Microsoft\jdk-21.0.1.12-hotspot)
                if let Ok(entries) = std::fs::read_dir(&base) {
                    for e in entries.flatten() {
                        if e.path().is_dir() {
                            push_glob(e.path(), "common-dirs", &format!("bin/{exe}"));
                        }
                    }
                }
            }
        }
        OsName::MacOs => {
            let exe = java_exe_name();
            for root in [
                "/Library/Java/JavaVirtualMachines",
                "/opt/homebrew/opt",
                "/usr/local/opt",
            ] {
                let exe_rel = if root.contains("opt") {
                    format!("bin/{exe}")
                } else {
                    format!("Contents/Home/bin/{exe}")
                };
                push_glob(PathBuf::from(root), "common-dirs", &exe_rel);
            }
            if let Some(home) = std::env::var_os("HOME") {
                push_glob(
                    PathBuf::from(home).join("Library/Java/JavaVirtualMachines"),
                    "common-dirs",
                    &format!("Contents/Home/bin/{exe}"),
                );
            }
        }
        OsName::Linux => {
            let exe = java_exe_name();
            for root in ["/usr/lib/jvm", "/usr/lib64/jvm", "/usr/java", "/opt"] {
                push_glob(PathBuf::from(root), "common-dirs", &format!("bin/{exe}"));
            }
            if let Some(home) = std::env::var_os("HOME") {
                push_glob(
                    PathBuf::from(home).join(".sdkman/candidates/java"),
                    "common-dirs",
                    &format!("bin/{exe}"),
                );
            }
        }
    }
    out
}

fn insert_unique(
    out: &mut Vec<JavaInstall>,
    seen: &mut HashSet<PathBuf>,
    install: Option<JavaInstall>,
) {
    if let Some(install) = install {
        let key = std::fs::canonicalize(&install.path).unwrap_or_else(|_| install.path.clone());
        if seen.insert(key) {
            out.push(install);
        }
    }
}

/// Detect Java installations from JAVA_HOME, PATH, the Windows registry and
/// common install directories.
pub fn detect_installed() -> Vec<JavaInstall> {
    let mut out: Vec<JavaInstall> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let exe = java_exe_name();

    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let home = PathBuf::from(home);
        insert_unique(
            &mut out,
            &mut seen,
            probe_java(&home.join("bin").join(&exe), "JAVA_HOME", false),
        );
    }
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&exe);
            if candidate.is_file() {
                insert_unique(&mut out, &mut seen, probe_java(&candidate, "PATH", false));
            }
        }
    }
    for home in registry_java_homes() {
        insert_unique(
            &mut out,
            &mut seen,
            probe_java(&home.join("bin").join(&exe), "registry", false),
        );
    }
    for (exe_path, source) in common_java_homes() {
        insert_unique(&mut out, &mut seen, probe_java(&exe_path, source, false));
    }
    out
}

/// Required Java major version for a version JSON.
///
/// Uses `javaVersion.majorVersion` when present. Otherwise falls back to
/// known boundaries: 1.20.5+ → 21, 1.18–1.20.4 → 17, 1.17 → 16, older → 8.
pub fn required_java_major(version: &VersionJson) -> u32 {
    if let Some(jv) = &version.java_version {
        return jv.major_version;
    }
    let id = &version.id;
    let nums: Vec<u32> = id
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    let (a, b, c) = (
        nums.first().copied().unwrap_or(0),
        nums.get(1).copied().unwrap_or(0),
        nums.get(2).copied().unwrap_or(0),
    );
    if a == 1 {
        if b > 20 || (b == 20 && c >= 5) {
            21
        } else if b >= 18 {
            17
        } else if b == 17 {
            16
        } else {
            8
        }
    } else if a >= 2 {
        // New calendar-style versioning (26.x+) targets the newest runtime.
        25
    } else {
        8
    }
}

/// Choose the best installed runtime for `required_major`:
/// exact match first, then the smallest newer major, then the newest older one.
pub fn select_java(required_major: u32, candidates: &[JavaInstall]) -> Option<JavaInstall> {
    if let Some(exact) = candidates.iter().find(|j| j.major == required_major) {
        return Some(exact.clone());
    }
    let mut newer: Vec<&JavaInstall> = candidates
        .iter()
        .filter(|j| j.major > required_major)
        .collect();
    newer.sort_by_key(|j| j.major);
    if let Some(j) = newer.first() {
        return Some((*j).clone());
    }
    let mut older: Vec<&JavaInstall> = candidates
        .iter()
        .filter(|j| j.major < required_major)
        .collect();
    older.sort_by_key(|j| std::cmp::Reverse(j.major));
    older.first().map(|j| (*j).clone())
}

/// Architecture of this machine.
pub fn host_arch() -> Arch {
    current_arch()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_version_outputs() {
        let modern = "openjdk version \"21.0.5\" 2024-10-15 LTS\nOpenJDK Runtime Environment Temurin-21.0.5+11 (build 21.0.5+11-LTS)\nOpenJDK 64-Bit Server VM Temurin-21.0.5+11 (build 21.0.5+11-LTS, mixed mode, sharing)";
        assert_eq!(
            parse_java_version_output(modern),
            Some(("21.0.5".into(), 21))
        );
        let eight =
            "java version \"1.8.0_392\"\nJava(TM) SE Runtime Environment (build 1.8.0_392-b08)";
        assert_eq!(
            parse_java_version_output(eight),
            Some(("1.8.0_392".into(), 8))
        );
        let jdk17 = "openjdk version \"17.0.9\" 2023-10-17";
        assert_eq!(
            parse_java_version_output(jdk17),
            Some(("17.0.9".into(), 17))
        );
        assert_eq!(parse_java_version_output("garbage"), None);
    }

    #[test]
    fn major_from_versions() {
        assert_eq!(major_from_version_string("1.8.0_392"), Some(8));
        assert_eq!(major_from_version_string("1.7.0"), Some(7));
        assert_eq!(major_from_version_string("17.0.9"), Some(17));
        assert_eq!(major_from_version_string("21"), Some(21));
        assert_eq!(major_from_version_string("25-ea"), Some(25));
        assert_eq!(major_from_version_string("1.8.0_392-b08"), Some(8));
        assert_eq!(major_from_version_string("abc"), None);
    }

    #[test]
    fn reads_release_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("release"),
            "IMPLEMENTOR=\"Eclipse Adoptium\"\nJAVA_VERSION=\"21.0.5\"\nOS_ARCH=\"x86_64\"\n",
        )
        .unwrap();
        let (version, major, vendor, arch) = read_release_file(dir.path()).unwrap();
        assert_eq!(version, "21.0.5");
        assert_eq!(major, 21);
        assert_eq!(vendor.as_deref(), Some("Eclipse Adoptium"));
        assert_eq!(arch, Some(Arch::X86_64));
    }

    #[test]
    fn required_major_from_version_json() {
        let latest =
            VersionJson::parse(include_str!("../../tests/fixtures/version_latest.json")).unwrap();
        assert_eq!(
            required_java_major(&latest),
            latest.java_version.as_ref().unwrap().major_version
        );
        let old =
            VersionJson::parse(include_str!("../../tests/fixtures/version_1_8_9.json")).unwrap();
        assert_eq!(required_java_major(&old), 8);

        let mk = |id: &str| VersionJson {
            id: id.into(),
            ..Default::default()
        };
        assert_eq!(required_java_major(&mk("1.21.4")), 21);
        assert_eq!(required_java_major(&mk("1.20.5")), 21);
        assert_eq!(required_java_major(&mk("1.20.4")), 17);
        assert_eq!(required_java_major(&mk("1.19.2")), 17);
        assert_eq!(required_java_major(&mk("1.18")), 17);
        assert_eq!(required_java_major(&mk("1.17.1")), 16);
        assert_eq!(required_java_major(&mk("1.16.5")), 8);
        assert_eq!(required_java_major(&mk("1.12.2")), 8);
        assert_eq!(required_java_major(&mk("26.4.1")), 25);
    }

    fn install(major: u32, path: &str) -> JavaInstall {
        JavaInstall {
            path: PathBuf::from(path),
            major,
            version: format!("{major}.0.1"),
            arch: Some(Arch::X86_64),
            vendor: None,
            source: "test".into(),
            managed: false,
        }
    }

    #[test]
    fn selects_best_java() {
        let candidates = vec![install(8, "a"), install(17, "b"), install(21, "c")];
        assert_eq!(
            select_java(17, &candidates).unwrap().path,
            PathBuf::from("b")
        );
        // required 16 → smallest newer = 17
        assert_eq!(
            select_java(16, &candidates).unwrap().path,
            PathBuf::from("b")
        );
        // required 25 → newest older = 21
        assert_eq!(
            select_java(25, &candidates).unwrap().path,
            PathBuf::from("c")
        );
        assert!(select_java(17, &[]).is_none());
    }

    #[test]
    fn host_arch_is_known() {
        assert!(matches!(
            host_arch(),
            Arch::X86_64 | Arch::Arm64 | Arch::X86
        ));
    }
}
