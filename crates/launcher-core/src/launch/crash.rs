//! Crash analysis: turns the exit code and console output into a
//! plain-English explanation with suggested fixes.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CrashAnalysis {
    /// Stable id of the matched rule (e.g. "wrong-java").
    pub matched: String,
    pub title: String,
    pub explanation: String,
    pub suggestions: Vec<String>,
    /// Last lines of console output, useful in the UI.
    pub log_excerpt: Vec<String>,
}

/// Map a Java class file version to the Java major that introduced it.
pub fn java_from_class_version(class_version: u32) -> Option<u32> {
    if (45..=120).contains(&class_version) {
        Some(class_version - 44)
    } else {
        None
    }
}

fn excerpt(output: &str, max_lines: usize) -> Vec<String> {
    let lines: Vec<&str> = output
        .lines()
        .map(|l| l.trim_end())
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].iter().map(|s| s.to_string()).collect()
}

/// Analyse a non-zero exit. Returns `None` for a clean exit (code 0).
pub fn analyze(exit_code: Option<i32>, output: &str) -> Option<CrashAnalysis> {
    if exit_code == Some(0) {
        return None;
    }
    let lower = output.to_lowercase();
    let has = |needle: &str| lower.contains(&needle.to_lowercase());

    let (matched, title, explanation, suggestions): (&str, &str, String, Vec<String>) = if has(
        "UnsupportedClassVersionError",
    ) || has(
        "compiled by a more recent version of the java runtime",
    ) {
        let needed = regex::Regex::new(r"class file version (\d+)")
            .ok()
            .and_then(|re| re.captures(&lower))
            .and_then(|c| c.get(1))
            .and_then(|m| m.as_str().parse::<u32>().ok())
            .and_then(java_from_class_version);
        let explanation = match needed {
                Some(v) => format!(
                    "This Minecraft version needs Java {v} (or newer), but the game started with an older Java. The mods or game files were compiled for a newer runtime."
                ),
                None => "This Minecraft version or one of its mods needs a newer Java version than the one selected for this instance.".to_string(),
            };
        (
                "wrong-java",
                "Wrong Java version",
                explanation,
                vec![
                    match needed {
                        Some(v) => format!("Switch this instance to Java {v} or newer in instance Settings."),
                        None => "Switch this instance to a newer Java version in instance Settings.".to_string(),
                    },
                    "Remove the instance's Java override and let the launcher download the right runtime automatically.".to_string(),
                ],
            )
    } else if has("java.lang.OutOfMemoryError") {
        (
                "out-of-memory",
                "Out of memory",
                "Java ran out of memory while the game was running. The instance memory limit is too low for its mods or settings.".to_string(),
                vec![
                    "Raise the maximum memory for this instance in Settings (for example 4096 MB).".to_string(),
                    "Close other memory-hungry apps before playing.".to_string(),
                    "Try the \"Low memory\" JVM preset for systems with little RAM.".to_string(),
                ],
            )
    } else if has("ModResolutionException")
        || has("Incompatible mods found")
        || has("Incompatible mod set")
        || has("Missing or unsupported mandatory dependencies")
        || has("which is missing")
    {
        (
                "missing-mod-dependency",
                "Missing mod dependency",
                "A mod needs another mod or a different version of a mod that is not installed. The message above lists what is missing.".to_string(),
                vec![
                    "Open the Mods tab and install the missing dependency, or update the mods involved.".to_string(),
                    "Check that every mod matches the instance's Minecraft version and mod loader.".to_string(),
                    "Remove the mod that reports the error if you do not need it.".to_string(),
                ],
            )
    } else if has("MixinApplyError")
        || has("MixinTransformerError")
        || has("InvalidInjectionException")
        || has("CRITICAL injection failure")
        || has("Mixin apply failed")
    {
        (
                "mod-conflict",
                "Mod conflict",
                "Two mods (or a mod and this Minecraft version) are incompatible: a mod could not patch the game code it expects.".to_string(),
                vec![
                    "Disable mods one by one to find the one that causes the crash.".to_string(),
                    "Update the mods involved to versions made for this Minecraft version.".to_string(),
                    "Check that the mods are built for this instance's mod loader.".to_string(),
                ],
            )
    } else if has("UnsatisfiedLinkError")
        || has("Failed to locate library")
        || has("Could not initialize class org.lwjgl")
    {
        (
                "native-library",
                "Native library failed to load",
                "Java found the game code but could not load a native library (for example LWJGL or OpenAL). This is usually an incomplete game file set, a Java architecture mismatch, or a missing system component.".to_string(),
                vec![
                    "Re-download the instance's version (the launcher verifies every file).".to_string(),
                    "Make sure the selected Java matches your system architecture (64-bit on a 64-bit OS).".to_string(),
                    "Update the graphics driver and the Visual C++ runtime, then try again.".to_string(),
                ],
            )
    } else if has("NoClassDefFoundError") || has("ClassNotFoundException") {
        (
                "missing-class",
                "Missing library or mod file",
                "Java could not find a class that Minecraft or a mod needs. A library may be missing or a mod may be incomplete.".to_string(),
                vec![
                    "Re-download the instance's version (the launcher verifies every file).".to_string(),
                    "Disable recently added mods and try again.".to_string(),
                ],
            )
    } else if has("GLFW error 65542")
        || has("wgl: the driver does not appear to support opengl")
        || has("pixel format not accelerated")
        || has("failed to create window")
        || has("glx: failed to create")
        || has("opengl")
    {
        (
                "graphics-driver",
                "Graphics driver problem",
                "The game could not create an OpenGL window. This is usually a graphics driver or remote-desktop issue, not a launcher problem.".to_string(),
                vec![
                    "Update the graphics driver from your GPU vendor.".to_string(),
                    "If you are on a remote desktop session, try launching from the local desktop.".to_string(),
                    "Try a different Java runtime in instance Settings.".to_string(),
                ],
            )
    } else if has("a fatal error has been detected by the java runtime environment")
        || has("exception_access_violation")
        || has("sigsegv")
        || has("hs_err_pid")
    {
        (
                "jvm-crash",
                "Java runtime crashed",
                "The Java virtual machine itself crashed. This is often caused by an incompatible Java version, a broken mod with native code, or a graphics driver bug.".to_string(),
                vec![
                    "Open the latest crash report or hs_err log for details.".to_string(),
                    "Try a different Java version in instance Settings.".to_string(),
                    "Disable mods that use native libraries (for example rendering tweaks).".to_string(),
                ],
            )
    } else if matches!(exit_code, Some(-1073741819) | Some(-1073741515)) {
        (
                "native-crash",
                "The game process crashed",
                "Windows terminated the game with a native error (access violation or missing DLL). This is usually a graphics driver or native library problem rather than a broken mod file.".to_string(),
                vec![
                    "Update the graphics driver from your GPU vendor.".to_string(),
                    "If the game offers a graphics backend setting, try OpenGL instead of Vulkan (options.txt: preferredGraphicsBackend).".to_string(),
                    "If it happens on every launch, try a different Java runtime in instance Settings.".to_string(),
                ],
            )
    } else {
        (
                "generic",
                "The game stopped unexpectedly",
                format!(
                    "Minecraft exited with code {} before the game closed normally. Open the latest log or crash report for details.",
                    exit_code.map(|c| c.to_string()).unwrap_or_else(|| "unknown".into())
                ),
                vec![
                    "Open the latest log from the console panel to see the last messages.".to_string(),
                    "Try starting the instance without mods.".to_string(),
                    "Check that the instance uses a compatible Java version.".to_string(),
                ],
            )
    };

    Some(CrashAnalysis {
        matched: matched.to_string(),
        title: title.to_string(),
        explanation,
        suggestions,
        log_excerpt: excerpt(output, 25),
    })
}

/// Newest file in `<game_dir>/crash-reports`.
pub fn latest_crash_report(game_dir: &Path) -> Option<PathBuf> {
    latest_file(&game_dir.join("crash-reports"), "txt")
}

/// `<game_dir>/logs/latest.log` when it exists.
pub fn latest_log(game_dir: &Path) -> Option<PathBuf> {
    let p = game_dir.join("logs").join("latest.log");
    p.is_file().then_some(p)
}

fn latest_file(dir: &Path, ext: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|e| e.to_str()) != Some(ext) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(std::time::UNIX_EPOCH);
        if best.as_ref().map(|(t, _)| modified > *t).unwrap_or(true) {
            best = Some((modified, path));
        }
    }
    best.map(|(_, p)| p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_exit_is_not_a_crash() {
        assert!(analyze(Some(0), "some log").is_none());
    }

    #[test]
    fn wrong_java() {
        let log = "Exception in thread \"main\" java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0";
        let a = analyze(Some(1), log).unwrap();
        assert_eq!(a.matched, "wrong-java");
        assert!(a.explanation.contains("Java 21"));
        assert!(a.suggestions.iter().any(|s| s.contains("Java 21")));
        assert!(!a.log_excerpt.is_empty());
    }

    #[test]
    fn out_of_memory() {
        let a = analyze(Some(1), "java.lang.OutOfMemoryError: Java heap space").unwrap();
        assert_eq!(a.matched, "out-of-memory");
        assert!(a.suggestions[0].contains("memory"));
    }

    #[test]
    fn mod_conflict_and_missing_dependency() {
        let conflict = analyze(Some(1), "org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error").unwrap();
        assert_eq!(conflict.matched, "mod-conflict");
        let missing = analyze(Some(1), "net.fabricmc.loader.impl.FormattedException: Mod resolution encountered an incompatible mod set!\nA potential solution has been determined:\n\t - Install sodium, which is missing").unwrap();
        assert_eq!(missing.matched, "missing-mod-dependency");
    }

    #[test]
    fn graphics_and_runtime_crash() {
        assert_eq!(
            analyze(
                Some(1),
                "GLFW error 65542: WGL: The driver does not appear to support OpenGL"
            )
            .unwrap()
            .matched,
            "graphics-driver"
        );
        assert_eq!(
            analyze(Some(134), "A fatal error has been detected by the Java Runtime Environment:\nEXCEPTION_ACCESS_VIOLATION").unwrap().matched,
            "jvm-crash"
        );
    }

    #[test]
    fn native_library_failure() {
        let log = "java.lang.UnsatisfiedLinkError: Failed to locate library: lwjgl.dll\nCaused by: java.lang.NoClassDefFoundError: Could not initialize class org.lwjgl.system.Library";
        let a = analyze(Some(-3), log).unwrap();
        assert_eq!(a.matched, "native-library");
        assert!(a.suggestions.iter().any(|s| s.contains("architecture")));
    }

    #[test]
    fn access_violation_exit_code() {
        let a = analyze(Some(-1073741819), "no useful stack in the output").unwrap();
        assert_eq!(a.matched, "native-crash");
        assert!(a.suggestions.iter().any(|s| s.contains("driver")));
    }

    #[test]
    fn generic_fallback() {
        let a = analyze(Some(1), "something odd happened").unwrap();
        assert_eq!(a.matched, "generic");
        assert!(a.explanation.contains('1'));
        assert!(!a.suggestions.is_empty());
    }

    #[test]
    fn class_version_mapping() {
        assert_eq!(java_from_class_version(52), Some(8));
        assert_eq!(java_from_class_version(61), Some(17));
        assert_eq!(java_from_class_version(65), Some(21));
        assert_eq!(java_from_class_version(69), Some(25));
        assert_eq!(java_from_class_version(0), None);
    }

    #[test]
    fn finds_latest_crash_report_and_log() {
        let dir = tempfile::tempdir().unwrap();
        let crashes = dir.path().join("crash-reports");
        std::fs::create_dir_all(&crashes).unwrap();
        std::fs::write(crashes.join("crash-old.txt"), b"old").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(crashes.join("crash-new.txt"), b"new").unwrap();
        assert_eq!(
            latest_crash_report(dir.path())
                .unwrap()
                .file_name()
                .unwrap(),
            "crash-new.txt"
        );
        assert!(latest_log(dir.path()).is_none());
        std::fs::create_dir_all(dir.path().join("logs")).unwrap();
        std::fs::write(dir.path().join("logs/latest.log"), b"log").unwrap();
        assert!(latest_log(dir.path()).is_some());
    }
}
