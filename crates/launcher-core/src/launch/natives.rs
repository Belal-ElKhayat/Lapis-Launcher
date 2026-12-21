//! Native library extraction into a fresh directory per launch.

use std::fs::File;
use std::io::copy;
use std::path::{Path, PathBuf};

use crate::error::{LauncherError, Result};
use crate::paths::safe_join;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeJar {
    pub path: PathBuf,
    /// Entry prefixes to skip (from `extract.exclude` in the version JSON).
    pub exclude: Vec<String>,
}

impl NativeJar {
    pub fn new(path: PathBuf, exclude: Vec<String>) -> Self {
        Self { path, exclude }
    }
}

fn is_excluded(name: &str, exclude: &[String]) -> bool {
    if name.starts_with("META-INF/") {
        return true;
    }
    exclude
        .iter()
        .any(|prefix| name.starts_with(prefix.as_str()))
}

/// Extract the native libraries from `jars` into `dest` (created if needed).
/// Entries matching `exclude` prefixes and `META-INF/` are skipped. Paths are
/// sanitised against zip-slip.
pub fn extract_natives(jars: &[NativeJar], dest: &Path) -> Result<usize> {
    std::fs::create_dir_all(dest)?;
    let mut count = 0usize;
    for jar in jars {
        let file = File::open(&jar.path).map_err(|e| {
            LauncherError::NotFound(format!("native library {}: {e}", jar.path.display()))
        })?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| LauncherError::Archive(format!("{}: {e}", jar.path.display())))?;
        for i in 0..zip.len() {
            let mut entry = zip
                .by_index(i)
                .map_err(|e| LauncherError::Archive(format!("{}: {e}", jar.path.display())))?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().replace('\\', "/");
            if is_excluded(&name, &jar.exclude) {
                continue;
            }
            // Some older native jars put everything under a top-level folder;
            // keep the relative structure, it still resolves via java.library.path.
            let target = match safe_join(dest, &name) {
                Ok(t) => t,
                Err(e) => {
                    tracing::warn!(entry = %name, error = %e, "skipping unsafe native entry");
                    continue;
                }
            };
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&target)?;
            copy(&mut entry, &mut out)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) -> NativeJar {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        NativeJar::new(path.to_path_buf(), Vec::new())
    }

    #[test]
    fn extracts_and_respects_exclude() {
        let dir = tempfile::tempdir().unwrap();
        let jar = write_zip(
            &dir.path().join("natives.jar"),
            &[
                ("META-INF/MANIFEST.MF", b"m"),
                ("liblwjgl.so", b"so"),
                ("windows/x64/OpenAL.dll", b"dll"),
                ("excluded/readme.txt", b"no"),
            ],
        );
        let jar = NativeJar::new(jar.path, vec!["excluded/".into()]);
        let dest = dir.path().join("natives");
        let n = extract_natives(&[jar], &dest).unwrap();
        assert_eq!(n, 2);
        assert!(dest.join("liblwjgl.so").is_file());
        assert!(dest.join("windows/x64/OpenAL.dll").is_file());
        assert!(!dest.join("META-INF/MANIFEST.MF").exists());
        assert!(!dest.join("excluded/readme.txt").exists());
    }

    #[test]
    fn rejects_zip_slip_in_natives() {
        let dir = tempfile::tempdir().unwrap();
        let jar = write_zip(
            &dir.path().join("evil.jar"),
            &[("../../evil.so", b"x"), ("ok.so", b"y")],
        );
        let dest = dir.path().join("natives");
        let n = extract_natives(&[jar], &dest).unwrap();
        assert_eq!(n, 1);
        assert!(dest.join("ok.so").is_file());
        assert!(!dir.path().join("evil.so").exists());
    }

    #[test]
    fn missing_jar_is_not_found() {
        let dir = tempfile::tempdir().unwrap();
        let jar = NativeJar::new(dir.path().join("missing.jar"), vec![]);
        let err = extract_natives(&[jar], &dir.path().join("n")).unwrap_err();
        assert!(matches!(err, LauncherError::NotFound(_)));
    }
}
