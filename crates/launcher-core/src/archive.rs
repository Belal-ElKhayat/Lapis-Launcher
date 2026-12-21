//! Safe archive extraction (zip-slip protected) used for runtimes, resource
//! packs and instance/modpack imports.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::error::{LauncherError, Result};
use crate::paths::safe_join;

/// Extract all files from a zip archive into `dest`.
pub fn extract_zip(archive: &Path, dest: &Path) -> Result<Vec<String>> {
    extract_zip_filtered(archive, dest, |_| true)
}

/// Extract the zip entries accepted by `filter` (called with the entry name).
pub fn extract_zip_filtered<F>(archive: &Path, dest: &Path, filter: F) -> Result<Vec<String>>
where
    F: Fn(&str) -> bool,
{
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| LauncherError::Archive(format!("invalid zip: {e}")))?;
    std::fs::create_dir_all(dest)?;
    let mut extracted = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| LauncherError::Archive(format!("zip entry error: {e}")))?;
        let name = entry.name().replace('\\', "/");
        if entry.is_dir() || name.ends_with('/') {
            continue;
        }
        if !filter(&name) {
            continue;
        }
        let target = safe_join(dest, &name)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&target)?;
        std::io::copy(&mut entry, &mut out)?;
        drop(out);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Some(mode) = entry.unix_mode() {
                if mode & 0o111 != 0 {
                    let _ = std::fs::set_permissions(
                        &target,
                        std::fs::Permissions::from_mode((mode & 0o777) | 0o600),
                    );
                }
            }
        }
        extracted.push(name);
    }
    Ok(extracted)
}

/// List entry names in a zip archive without extracting.
pub fn list_zip(archive: &Path) -> Result<Vec<String>> {
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| LauncherError::Archive(format!("invalid zip: {e}")))?;
    let mut names = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        let entry = zip
            .by_index(i)
            .map_err(|e| LauncherError::Archive(format!("zip entry error: {e}")))?;
        names.push(entry.name().replace('\\', "/"));
    }
    Ok(names)
}

/// Read one zip entry into memory (size-limited to protect against zip bombs).
pub fn read_zip_entry(archive: &Path, entry_name: &str, max_bytes: u64) -> Result<Option<Vec<u8>>> {
    let file = File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| LauncherError::Archive(format!("invalid zip: {e}")))?;
    let entry = match zip.by_name(entry_name) {
        Ok(entry) => entry,
        Err(_) => return Ok(None),
    };
    if entry.size() > max_bytes {
        return Err(LauncherError::Archive(format!(
            "archive entry {entry_name} is too large"
        )));
    }
    let mut buf = Vec::new();
    entry
        .take(max_bytes + 1)
        .read_to_end(&mut buf)
        .map_err(|e| LauncherError::Archive(e.to_string()))?;
    if buf.len() as u64 > max_bytes {
        return Err(LauncherError::Archive(format!(
            "archive entry {entry_name} is too large"
        )));
    }
    Ok(Some(buf))
}

/// Extract a gzip-compressed tar archive into `dest`. Regular files only
/// (symlinks and hard links are skipped).
pub fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<Vec<String>> {
    let file = File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    std::fs::create_dir_all(dest)?;
    let mut extracted = Vec::new();
    let entries = tar
        .entries()
        .map_err(|e| LauncherError::Archive(format!("invalid tar: {e}")))?;
    for entry in entries {
        let mut entry =
            entry.map_err(|e| LauncherError::Archive(format!("tar entry error: {e}")))?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .map_err(|e| LauncherError::Archive(e.to_string()))?
            .to_string_lossy()
            .to_string();
        let target = safe_join(dest, &path)?;
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        entry
            .unpack(&target)
            .map_err(|e| LauncherError::Archive(format!("tar extract failed: {e}")))?;
        extracted.push(path);
    }
    Ok(extracted)
}

/// Find `bin/java(.exe)` inside an extracted runtime directory, looking a few
/// levels deep (Adoptium archives wrap everything in a versioned folder).
pub fn find_java_executable(root: &Path) -> Option<PathBuf> {
    let exe_name = format!(
        "bin/java{}",
        crate::versions::rules::current_os().exe_suffix()
    );
    let direct = [
        root.join(&exe_name),
        root.join("jre.bundle/Contents/Home").join(&exe_name),
        root.join("Contents/Home").join(&exe_name),
        root.join("bin").join(format!(
            "java{}",
            crate::versions::rules::current_os().exe_suffix()
        )),
    ];
    for candidate in direct {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    fn walk(dir: &Path, exe_name: &str, depth: u32) -> Option<PathBuf> {
        if depth == 0 {
            return None;
        }
        let entries = std::fs::read_dir(dir).ok()?;
        let mut subdirs = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let candidate = path.join(exe_name);
                if candidate.is_file() {
                    return Some(candidate);
                }
                subdirs.push(path);
            }
        }
        for sub in subdirs {
            if let Some(found) = walk(&sub, exe_name, depth - 1) {
                return Some(found);
            }
        }
        None
    }
    walk(root, &exe_name, 5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn extracts_zip_and_reads_entry() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        write_zip(
            &archive,
            &[
                ("mods/a.jar", b"abc"),
                ("config/x.toml", b"cfg"),
                ("dir/", b""),
            ],
        );
        let out = dir.path().join("out");
        let names = extract_zip(&archive, &out).unwrap();
        assert_eq!(names.len(), 2);
        assert_eq!(std::fs::read(out.join("mods/a.jar")).unwrap(), b"abc");
        assert!(out.join("config/x.toml").is_file());
        let data = read_zip_entry(&archive, "config/x.toml", 1024)
            .unwrap()
            .unwrap();
        assert_eq!(data, b"cfg");
        assert!(read_zip_entry(&archive, "config/x.toml", 2).is_err());
        assert!(read_zip_entry(&archive, "missing", 1024).unwrap().is_none());
        let listed = list_zip(&archive).unwrap();
        assert!(listed.contains(&"mods/a.jar".to_string()));
    }

    #[test]
    fn rejects_zip_slip() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("evil.zip");
        write_zip(&archive, &[("../evil.txt", b"boom"), ("ok.txt", b"ok")]);
        let out = dir.path().join("out");
        let res = extract_zip(&archive, &out);
        assert!(res.is_err());
        assert!(!dir.path().join("evil.txt").exists());
    }

    #[test]
    fn filtered_extract() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.zip");
        write_zip(&archive, &[("mods/a.jar", b"1"), ("overrides/b.txt", b"2")]);
        let out = dir.path().join("out");
        let names = extract_zip_filtered(&archive, &out, |n| n.starts_with("overrides/")).unwrap();
        assert_eq!(names, vec!["overrides/b.txt".to_string()]);
        assert!(!out.join("mods/a.jar").exists());
    }

    #[test]
    fn finds_java_deep_in_tree() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("jdk-21-jre/bin");
        std::fs::create_dir_all(&deep).unwrap();
        let exe = deep.join(format!(
            "java{}",
            crate::versions::rules::current_os().exe_suffix()
        ));
        std::fs::write(&exe, b"x").unwrap();
        assert_eq!(find_java_executable(dir.path()), Some(exe));
    }
}
