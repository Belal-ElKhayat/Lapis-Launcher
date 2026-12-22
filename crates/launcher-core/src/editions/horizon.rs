//! Horizon edition: detection and direct launch.
//!
//! Horizon (<https://playhorizon.dev>, <https://github.com/horizon-rust/horizon>)
//! is Minecraft Java Edition rewritten in Rust. Its launcher installs the game
//! under `<horizon-launcher>/versions/<tag>/` and prepares resources (from the
//! user's own Java Edition copy) under
//! `<version>/.local/horizon-client/<minecraft version>/`.
//!
//! Lapis never runs the Horizon launcher at play time: it finds the newest
//! installed and prepared `horizon-client` executable and starts it directly.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::accounts::LaunchSession;
use crate::error::{LauncherError, Result};
use crate::launch::args::{QuickPlay, Resolution};

/// Game executable name inside a version folder.
pub fn game_executable_name() -> &'static str {
    if cfg!(windows) {
        "horizon-client.exe"
    } else {
        "horizon-client"
    }
}

/// Used when a version folder has no readable `research-lock.json`.
pub const FALLBACK_MC_VERSION: &str = "26.3";
/// Marker written by `horizon-prepare` when resources are ready.
pub const RESOURCES_MARKER: &str = "horizon-resources.json";

/// One Horizon version found in the Horizon launcher's data folder.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HorizonInstall {
    /// Version tag as installed, e.g. `v0.2.97`.
    pub version: String,
    /// Minecraft version whose resources this build uses, e.g. `26.3`.
    pub mc_version: String,
    /// `horizon-client.exe` (or `horizon-client`).
    pub game: PathBuf,
    /// Prepared resources directory passed as `--resources`.
    pub resources: PathBuf,
    /// Horizon game data folder (`%APPDATA%\horizon`, `HORIZON_HOME`).
    pub game_home: PathBuf,
    /// True when the prepared-resources marker exists.
    pub prepared: bool,
}

/// Horizon launcher home (`HORIZON_LAUNCHER_HOME`, else `<data dir>/horizon-launcher`).
pub fn launcher_home() -> Option<PathBuf> {
    env_path("HORIZON_LAUNCHER_HOME")
        .or_else(|| base_data_dir().map(|d| d.join("horizon-launcher")))
}

/// Horizon game data home (`HORIZON_HOME`, else `<data dir>/horizon`).
pub fn game_home() -> Option<PathBuf> {
    env_path("HORIZON_HOME").or_else(|| base_data_dir().map(|d| d.join("horizon")))
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
}

fn base_data_dir() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.data_dir().to_path_buf())
}

/// Numeric components of a version tag, used to order installed versions
/// newest first. `v0.2.97-nightly` becomes `[0, 2, 97]`.
pub fn version_parts(tag: &str) -> Vec<u64> {
    let core = tag
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    core.split('.')
        .map_while(|part| part.parse::<u64>().ok())
        .collect()
}

fn is_safe_component(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value.len() <= 64
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn read_mc_version(version_dir: &Path) -> String {
    std::fs::read_to_string(version_dir.join("research-lock.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|value| {
            value
                .get("minecraft")
                .and_then(|mc| mc.get("version"))
                .and_then(|v| v.as_str())
                .map(str::to_string)
        })
        .filter(|v| is_safe_component(v))
        .unwrap_or_else(|| FALLBACK_MC_VERSION.to_string())
}

/// Scan explicit Horizon folders, newest version first. Only versions with
/// the launcher's `.installed` marker and the game executable are returned.
pub fn installed_in(launcher_home: &Path, game_home: &Path) -> Vec<HorizonInstall> {
    let versions_dir = launcher_home.join("versions");
    let Ok(entries) = std::fs::read_dir(&versions_dir) else {
        return Vec::new();
    };
    let exe_name = game_executable_name();
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        if !dir.join(".installed").exists() {
            continue;
        }
        let game = dir.join(exe_name);
        if !game.is_file() {
            continue;
        }
        let Some(tag) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        if tag.is_empty() {
            continue;
        }
        let mc_version = read_mc_version(&dir);
        let resources = dir.join(".local").join("horizon-client").join(&mc_version);
        let prepared = resources.join(RESOURCES_MARKER).is_file();
        out.push(HorizonInstall {
            version: tag,
            mc_version,
            game,
            resources,
            game_home: game_home.to_path_buf(),
            prepared,
        });
    }
    out.sort_by(|a, b| {
        version_parts(&b.version)
            .cmp(&version_parts(&a.version))
            .then_with(|| b.version.cmp(&a.version))
    });
    out
}

/// Detected Horizon builds on this machine, newest first.
pub fn installed() -> Vec<HorizonInstall> {
    let Some(launcher) = launcher_home() else {
        return Vec::new();
    };
    let game = game_home().unwrap_or_else(|| launcher.clone());
    installed_in(&launcher, &game)
}

/// Newest installed build whose resources are prepared, ready to launch.
pub fn detect_in(launcher_home: &Path, game_home: &Path) -> Option<HorizonInstall> {
    installed_in(launcher_home, game_home)
        .into_iter()
        .find(|install| install.prepared)
}

/// Newest prepared Horizon install on this machine.
pub fn detect() -> Option<HorizonInstall> {
    installed().into_iter().find(|install| install.prepared)
}

/// Friendly error explaining how to get Horizon ready.
pub fn not_ready_error() -> LauncherError {
    if let Some(latest) = installed().first() {
        LauncherError::Unsupported(format!(
            "Horizon {} is installed, but its resources are not prepared yet. Open the Horizon launcher and press Play once, then try again.",
            latest.version
        ))
    } else {
        LauncherError::Unsupported(
            "Horizon is not installed. Install Horizon with its launcher, press Play once to prepare its resources, then try again."
                .to_string(),
        )
    }
}

/// Build the arguments for a direct `horizon-client` launch.
///
/// The launcher passes `--resources` and, for signed-in Microsoft accounts,
/// `--session-file` (read once and deleted by the game). Offline accounts use
/// `--name` only.
pub fn build_launch_args(
    install: &HorizonInstall,
    username: &str,
    session_file: Option<&Path>,
    resolution: Option<Resolution>,
    quick_play: Option<&QuickPlay>,
) -> Vec<String> {
    let mut args = vec![
        "--resources".to_string(),
        install.resources.to_string_lossy().to_string(),
        "--name".to_string(),
        username.to_string(),
    ];
    if let Some(path) = session_file {
        args.push("--session-file".to_string());
        args.push(path.to_string_lossy().to_string());
    }
    if let Some(res) = resolution {
        args.push("--width".to_string());
        args.push(res.width.to_string());
        args.push("--height".to_string());
        args.push(res.height.to_string());
    }
    match quick_play {
        Some(QuickPlay::Singleplayer(world)) => {
            args.push("--quickPlaySingleplayer".to_string());
            args.push(world.clone());
        }
        Some(QuickPlay::Multiplayer(host)) => {
            args.push("--quickPlayMultiplayer".to_string());
            args.push(host.clone());
        }
        Some(QuickPlay::Realms(_)) | None => {}
    }
    args
}

/// True when the session has a real Microsoft token that Horizon should read
/// from a short-lived session file. Offline sessions only pass `--name`.
pub fn needs_session_file(session: &LaunchSession) -> bool {
    session.user_type == "msa" && !session.access_token.is_empty()
}

#[derive(Serialize)]
struct HorizonSessionFile<'a> {
    name: &'a str,
    uuid: &'a str,
    access_token: &'a str,
    user_type: &'a str,
    xuid: Option<&'a str>,
}

/// Write a read-once session file in the format Horizon expects.
pub fn write_session_file(dir: &Path, session: &LaunchSession) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("session-{}.json", uuid::Uuid::new_v4().simple()));
    let payload = HorizonSessionFile {
        name: &session.username,
        uuid: &session.uuid,
        access_token: &session.access_token,
        user_type: "msa",
        xuid: session.xuid.as_deref(),
    };
    let bytes = serde_json::to_vec(&payload)?;
    std::fs::write(&path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(root: &Path, tag: &str, mc: &str, installed: bool, prepared: bool) {
        let dir = root.join("horizon-launcher").join("versions").join(tag);
        std::fs::create_dir_all(dir.join(".local").join("horizon-client").join(mc)).unwrap();
        if installed {
            std::fs::write(dir.join(".installed"), b"").unwrap();
        }
        std::fs::write(dir.join(game_executable_name()), b"fake").unwrap();
        if prepared {
            std::fs::write(
                dir.join(".local")
                    .join("horizon-client")
                    .join(mc)
                    .join(RESOURCES_MARKER),
                b"{}",
            )
            .unwrap();
        }
        let lock = serde_json::json!({ "minecraft": { "version": mc } });
        std::fs::write(dir.join("research-lock.json"), lock.to_string()).unwrap();
    }

    fn session(user_type: &str, token: &str) -> LaunchSession {
        LaunchSession {
            account_id: "acc".into(),
            username: "Steve".into(),
            uuid: "00000000-0000-0000-0000-000000000001".into(),
            access_token: token.into(),
            user_type: user_type.into(),
            xuid: (user_type == "msa").then(|| "12345".to_string()),
            client_id: None,
        }
    }

    #[test]
    fn version_ordering_is_numeric() {
        let mut tags = vec!["v0.2.9", "v0.2.97", "v0.2.48", "v0.10.1-rc1"];
        tags.sort_by_key(|a| std::cmp::Reverse(version_parts(a)));
        assert_eq!(tags, vec!["v0.10.1-rc1", "v0.2.97", "v0.2.48", "v0.2.9"]);
        assert_eq!(version_parts("V1.2.3-nightly"), vec![1, 2, 3]);
    }

    #[test]
    fn detects_newest_prepared_install() {
        let tmp = tempfile::tempdir().unwrap();
        let launcher = tmp.path().join("horizon-launcher");
        let game = tmp.path().join("horizon");
        fixture(tmp.path(), "v0.2.9", "26.3", true, true);
        fixture(tmp.path(), "v0.2.97", "26.3", true, true);
        fixture(tmp.path(), "v0.2.48", "26.3", true, false);
        let found = installed_in(&launcher, &game);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].version, "v0.2.97");
        assert_eq!(found[0].mc_version, "26.3");
        assert_eq!(found[0].game_home, game);
        let ready = detect_in(&launcher, &game).unwrap();
        assert_eq!(ready.version, "v0.2.97");
        assert!(ready.prepared);
        assert!(ready
            .resources
            .ends_with(Path::new(".local").join("horizon-client").join("26.3")));
    }

    #[test]
    fn falls_back_to_older_prepared_when_newest_is_not_ready() {
        let tmp = tempfile::tempdir().unwrap();
        let launcher = tmp.path().join("horizon-launcher");
        let game = tmp.path().join("horizon");
        fixture(tmp.path(), "v0.2.48", "26.3", true, true);
        fixture(tmp.path(), "v0.2.97", "26.3", true, false);
        let ready = detect_in(&launcher, &game).unwrap();
        assert_eq!(ready.version, "v0.2.48");
    }

    #[test]
    fn requires_installed_marker_and_executable() {
        let tmp = tempfile::tempdir().unwrap();
        let launcher = tmp.path().join("horizon-launcher");
        let game = tmp.path().join("horizon");
        fixture(tmp.path(), "v0.3.0", "26.3", false, true);
        fixture(tmp.path(), "v0.2.97", "26.3", true, true);
        std::fs::remove_file(
            launcher
                .join("versions")
                .join("v0.2.97")
                .join(game_executable_name()),
        )
        .unwrap();
        assert!(installed_in(&launcher, &game).is_empty());
        assert!(detect_in(&launcher, &game).is_none());
    }

    #[test]
    fn missing_version_lock_falls_back() {
        let tmp = tempfile::tempdir().unwrap();
        let launcher = tmp.path().join("horizon-launcher");
        let game = tmp.path().join("horizon");
        fixture(tmp.path(), "v0.2.97", "26.3", true, false);
        let dir = launcher.join("versions").join("v0.2.97");
        std::fs::remove_file(dir.join("research-lock.json")).unwrap();
        let found = installed_in(&launcher, &game);
        assert_eq!(found[0].mc_version, FALLBACK_MC_VERSION);
        assert!(!found[0].prepared);
    }

    #[test]
    fn build_args_for_offline_account() {
        let install = HorizonInstall {
            version: "v0.2.97".into(),
            mc_version: "26.3".into(),
            game: PathBuf::from("horizon-client.exe"),
            resources: PathBuf::from("res"),
            game_home: PathBuf::from("home"),
            prepared: true,
        };
        let args = build_launch_args(
            &install,
            "Steve",
            None,
            Some(Resolution {
                width: 1280,
                height: 720,
            }),
            Some(&QuickPlay::Singleplayer("My World".into())),
        );
        assert_eq!(
            args,
            vec![
                "--resources",
                "res",
                "--name",
                "Steve",
                "--width",
                "1280",
                "--height",
                "720",
                "--quickPlaySingleplayer",
                "My World",
            ]
        );
        assert!(!needs_session_file(&session("legacy", "0")));
        assert!(needs_session_file(&session("msa", "token")));
    }

    #[test]
    fn build_args_for_msa_session_and_server() {
        let install = HorizonInstall {
            version: "v0.2.97".into(),
            mc_version: "26.3".into(),
            game: PathBuf::from("horizon-client.exe"),
            resources: PathBuf::from("res"),
            game_home: PathBuf::from("home"),
            prepared: true,
        };
        let args = build_launch_args(
            &install,
            "Alex",
            Some(Path::new("session.json")),
            None,
            Some(&QuickPlay::Multiplayer("play.example.org:25565".into())),
        );
        assert_eq!(
            args,
            vec![
                "--resources",
                "res",
                "--name",
                "Alex",
                "--session-file",
                "session.json",
                "--quickPlayMultiplayer",
                "play.example.org:25565",
            ]
        );
    }

    #[test]
    fn session_file_has_horizon_format_and_is_private() {
        let tmp = tempfile::tempdir().unwrap();
        let path = write_session_file(tmp.path(), &session("msa", "secret-token")).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["name"], "Steve");
        assert_eq!(value["uuid"], "00000000-0000-0000-0000-000000000001");
        assert_eq!(value["access_token"], "secret-token");
        assert_eq!(value["user_type"], "msa");
        assert_eq!(value["xuid"], "12345");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }
}
