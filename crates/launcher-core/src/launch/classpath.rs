//! Classpath assembly.

use std::path::{Path, PathBuf};

use crate::versions::rules::OsName;

/// Classpath separator for the target OS.
pub fn path_separator(os: OsName) -> &'static str {
    match os {
        OsName::Windows => ";",
        OsName::MacOs | OsName::Linux => ":",
    }
}

/// Join library jars and the client jar into a classpath string.
/// The client jar is always last, as the official launcher does.
pub fn build_classpath(library_jars: &[PathBuf], client_jar: &Path, os: OsName) -> String {
    let mut parts: Vec<String> = Vec::with_capacity(library_jars.len() + 1);
    for jar in library_jars {
        let s = jar.to_string_lossy().to_string();
        if !parts.contains(&s) {
            parts.push(s);
        }
    }
    let client = client_jar.to_string_lossy().to_string();
    if !parts.contains(&client) {
        parts.push(client);
    }
    parts.join(path_separator(os))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separator_per_os() {
        assert_eq!(path_separator(OsName::Windows), ";");
        assert_eq!(path_separator(OsName::Linux), ":");
        assert_eq!(path_separator(OsName::MacOs), ":");
    }

    #[test]
    fn client_jar_is_last_and_duplicates_removed() {
        let libs = vec![PathBuf::from("/l/a.jar"), PathBuf::from("/l/b.jar")];
        let cp = build_classpath(&libs, Path::new("/v/client.jar"), OsName::Linux);
        assert_eq!(cp, "/l/a.jar:/l/b.jar:/v/client.jar");
        let cp_win = build_classpath(&libs, Path::new("C:/v/client.jar"), OsName::Windows);
        assert!(cp_win.ends_with("C:/v/client.jar"));
        assert!(cp_win.contains(';'));
        // duplicate library path collapses
        let libs_dup = vec![
            PathBuf::from("/l/a.jar"),
            PathBuf::from("/l/a.jar"),
            PathBuf::from("/v/client.jar"),
        ];
        assert_eq!(
            build_classpath(&libs_dup, Path::new("/v/client.jar"), OsName::Linux),
            "/l/a.jar:/v/client.jar"
        );
    }
}
