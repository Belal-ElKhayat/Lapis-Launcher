//! Launch argument construction: placeholders, JVM arguments, GC presets,
//! game arguments and quick-play.

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::accounts::LaunchSession;
use crate::brand::{APP_DISPLAY_NAME, APP_VERSION};
use crate::error::{LauncherError, Result};
use crate::versions::rules::{OsName, RuleContext};
use crate::versions::version_json::{game_arguments, jvm_arguments, substitute, VersionJson};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuickPlay {
    Singleplayer(String),
    Multiplayer(String),
    Realms(String),
}

impl QuickPlay {
    pub fn feature(&self) -> &'static str {
        match self {
            QuickPlay::Singleplayer(_) => "is_quick_play_singleplayer",
            QuickPlay::Multiplayer(_) => "is_quick_play_multiplayer",
            QuickPlay::Realms(_) => "is_quick_play_realms",
        }
    }

    pub fn args(&self) -> Vec<String> {
        match self {
            QuickPlay::Singleplayer(world) => vec!["--quickPlaySingleplayer".into(), world.clone()],
            QuickPlay::Multiplayer(addr) => vec!["--quickPlayMultiplayer".into(), addr.clone()],
            QuickPlay::Realms(id) => vec!["--quickPlayRealms".into(), id.clone()],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JvmPreset {
    Balanced,
    LowMemory,
    Performance,
}

impl JvmPreset {
    pub fn parse(s: &str) -> Self {
        match s {
            "low-memory" => JvmPreset::LowMemory,
            "performance" => JvmPreset::Performance,
            _ => JvmPreset::Balanced,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            JvmPreset::Balanced => "balanced",
            JvmPreset::LowMemory => "low-memory",
            JvmPreset::Performance => "performance",
        }
    }

    /// Garbage collector flags per preset. Kept conservative and documented
    /// in `docs/DECISIONS.md`.
    pub fn flags(self) -> &'static [&'static str] {
        match self {
            JvmPreset::Balanced => &[
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=200",
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+DisableExplicitGC",
                "-XX:+AlwaysPreTouch",
                "-XX:G1NewSizePercent=30",
                "-XX:G1MaxNewSizePercent=40",
                "-XX:G1HeapRegionSize=8M",
                "-XX:G1ReservePercent=20",
            ],
            JvmPreset::LowMemory => &[
                "-XX:+UseG1GC",
                "-XX:MaxGCPauseMillis=100",
                "-XX:G1HeapRegionSize=4M",
                "-XX:+UseStringDeduplication",
                "-XX:ParallelGCThreads=2",
                "-XX:ConcGCThreads=1",
            ],
            JvmPreset::Performance => &[
                "-XX:+UseG1GC",
                "-XX:+ParallelRefProcEnabled",
                "-XX:MaxGCPauseMillis=200",
                "-XX:+UnlockExperimentalVMOptions",
                "-XX:+DisableExplicitGC",
                "-XX:+AlwaysPreTouch",
                "-XX:G1NewSizePercent=40",
                "-XX:G1MaxNewSizePercent=50",
                "-XX:G1HeapRegionSize=16M",
                "-XX:G1ReservePercent=15",
                "-XX:G1MixedGCLiveThresholdPercent=90",
                "-XX:G1RSetUpdatingPauseTimePercent=5",
                "-XX:SurvivorRatio=32",
                "-XX:MaxTenuringThreshold=1",
            ],
        }
    }
}

/// Pair returned by [`build_placeholders`] along with a context that has the
/// right feature flags for the launch.
pub fn launch_context(
    resolution: Option<Resolution>,
    quick_play: Option<&QuickPlay>,
    demo: bool,
) -> RuleContext {
    let mut ctx = RuleContext::current();
    ctx.features.insert("is_demo_user".into(), demo);
    ctx.features
        .insert("has_custom_resolution".into(), resolution.is_some());
    ctx.features
        .insert("has_quick_plays_support".into(), quick_play.is_some());
    for qp in [
        "is_quick_play_singleplayer",
        "is_quick_play_multiplayer",
        "is_quick_play_realms",
    ] {
        let enabled = quick_play.map(|q| q.feature() == qp).unwrap_or(false);
        ctx.features.insert(qp.into(), enabled);
    }
    ctx
}

/// All `${...}` placeholder values used by Minecraft version JSON files.
#[allow(clippy::too_many_arguments)]
pub fn build_placeholders(
    version: &VersionJson,
    session: &LaunchSession,
    version_name: &str,
    game_dir: &Path,
    assets_dir: &Path,
    natives_dir: &Path,
    classpath: &str,
    resolution: Option<Resolution>,
) -> HashMap<String, String> {
    let mut vars: HashMap<String, String> = HashMap::new();
    let s = |p: &Path| p.to_string_lossy().to_string();
    let index_name = version
        .asset_index
        .as_ref()
        .map(|a| a.id.clone())
        .or_else(|| version.assets.clone())
        .unwrap_or_else(|| "legacy".into());
    let version_type = version.kind.clone().unwrap_or_else(|| "release".into());
    vars.insert("auth_player_name".into(), session.username.clone());
    vars.insert("auth_uuid".into(), session.uuid.clone());
    vars.insert("auth_access_token".into(), session.access_token.clone());
    vars.insert(
        "auth_session".into(),
        format!("token:{}:{}", session.access_token, session.uuid),
    );
    vars.insert("auth_xuid".into(), session.xuid.clone().unwrap_or_default());
    vars.insert("user_type".into(), session.user_type.clone());
    vars.insert("user_properties".into(), "{}".into());
    vars.insert("version_name".into(), version_name.to_string());
    vars.insert("version_type".into(), version_type);
    vars.insert("game_directory".into(), s(game_dir));
    vars.insert("assets_root".into(), s(assets_dir));
    vars.insert(
        "game_assets".into(),
        s(&assets_dir.join("virtual").join(&index_name)),
    );
    vars.insert("assets_index_name".into(), index_name);
    vars.insert("natives_directory".into(), s(natives_dir));
    vars.insert("classpath".into(), classpath.to_string());
    vars.insert(
        "classpath_separator".into(),
        crate::launch::classpath::path_separator(crate::versions::rules::current_os()).to_string(),
    );
    vars.insert("library_directory".into(), String::new());
    vars.insert("launcher_name".into(), APP_DISPLAY_NAME.to_string());
    vars.insert("launcher_version".into(), APP_VERSION.to_string());
    vars.insert(
        "clientid".into(),
        session.client_id.clone().unwrap_or_default(),
    );
    vars.insert(
        "resolution_width".into(),
        resolution.map(|r| r.width).unwrap_or(854).to_string(),
    );
    vars.insert(
        "resolution_height".into(),
        resolution.map(|r| r.height).unwrap_or(480).to_string(),
    );
    vars.insert("quickPlayPath".into(), String::new());
    vars
}

/// Parse "1.20.4" / "26.4.1" into a comparable tuple.
pub fn version_tuple(id: &str) -> (u32, u32, u32) {
    let mut parts = id
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok());
    let a = parts.next().unwrap_or(0);
    let b = parts.next().unwrap_or(0);
    let c = parts.next().unwrap_or(0);
    if a == 1 {
        (1, b, c)
    } else {
        (a, b, c)
    }
}

/// True when the version supports quick-play arguments (1.20+).
pub fn supports_quick_play(version: &VersionJson) -> bool {
    if let Some(args) = &version.arguments {
        if args.game.iter().any(|a| {
            serde_json::to_string(a)
                .map(|s| s.contains("quickPlay"))
                .unwrap_or(false)
        }) {
            return true;
        }
    }
    version_tuple(&version.id) >= (1, 20, 0)
}

/// True when the version uses LWJGL 3 (1.13+), which needs
/// `-XstartOnFirstThread` on macOS.
pub fn needs_start_on_first_thread(version: &VersionJson) -> bool {
    let t = version_tuple(&version.id);
    t >= (1, 13, 0)
}

/// Build the full JVM argument list.
#[allow(clippy::too_many_arguments)]
pub fn build_jvm_args(
    version: &VersionJson,
    ctx: &RuleContext,
    vars: &HashMap<String, String>,
    memory_mb: u32,
    min_memory_mb: Option<u32>,
    preset: JvmPreset,
    custom_args: &[String],
    log_config: Option<(&str, &Path)>,
) -> Vec<String> {
    let mut args = jvm_arguments(version, ctx, vars);

    // Logging configuration (log4j2 XML) from the version JSON.
    if let Some((template, path)) = log_config {
        let mut log_vars = HashMap::new();
        log_vars.insert("path".to_string(), path.to_string_lossy().to_string());
        let rendered = substitute(template, &log_vars);
        if !rendered.is_empty() {
            args.push(rendered);
        }
    }

    let xmx = memory_mb.clamp(256, 65_536);
    let xms = min_memory_mb
        .unwrap_or_else(|| (xmx / 2).clamp(128, 1024))
        .min(xmx);
    args.push(format!("-Xms{xms}m"));
    args.push(format!("-Xmx{xmx}m"));

    for flag in preset.flags() {
        if !args.iter().any(|a| a == flag) {
            args.push((*flag).to_string());
        }
    }

    if ctx.os == OsName::MacOs
        && needs_start_on_first_thread(version)
        && !args.iter().any(|a| a == "-XstartOnFirstThread")
    {
        args.push("-XstartOnFirstThread".into());
    }

    for custom in custom_args {
        for token in custom.split_whitespace() {
            if !token.is_empty() {
                args.push(token.to_string());
            }
        }
    }
    args
}

/// Build game arguments from the version JSON and quick-play options.
pub fn build_game_args(
    version: &VersionJson,
    ctx: &RuleContext,
    vars: &HashMap<String, String>,
    quick_play: Option<&QuickPlay>,
    demo: bool,
) -> Result<Vec<String>> {
    // Quick-play placeholders used by 1.20+ version JSON files.
    let mut vars = vars.clone();
    if let Some(qp) = quick_play {
        match qp {
            QuickPlay::Singleplayer(world) => {
                vars.insert("quickPlaySingleplayer".into(), world.clone());
            }
            QuickPlay::Multiplayer(addr) => {
                vars.insert("quickPlayMultiplayer".into(), addr.clone());
            }
            QuickPlay::Realms(id) => {
                vars.insert("quickPlayRealms".into(), id.clone());
            }
        }
        if !vars.contains_key("quickPlayPath")
            || vars
                .get("quickPlayPath")
                .map(|v| v.is_empty())
                .unwrap_or(true)
        {
            let log_path = vars
                .get("game_directory")
                .map(|g| format!("{g}/logs/quickPlay.log"))
                .unwrap_or_default();
            vars.insert("quickPlayPath".into(), log_path);
        }
    }
    let mut args = game_arguments(version, ctx, &vars)?;
    if demo && !args.iter().any(|a| a == "--demo") {
        args.push("--demo".into());
    }
    if let Some(qp) = quick_play {
        if supports_quick_play(version) {
            // Version JSONs that declare quick-play arguments already include
            // the right flags via their rules; only add them otherwise.
            let flag = qp.args()[0].clone();
            if !args.iter().any(|a| a == &flag) {
                args.extend(qp.args());
            }
        } else {
            return Err(LauncherError::InvalidInput(format!(
                "Version {} does not support quick play. Start the game normally instead.",
                version.id
            )));
        }
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> LaunchSession {
        LaunchSession {
            account_id: "id".into(),
            username: "Steve".into(),
            uuid: "5627dd98-e6be-3c21-b8a8-e92344183641".into(),
            access_token: "tok".into(),
            user_type: "msa".into(),
            xuid: Some("123".into()),
            client_id: Some("cid".into()),
        }
    }

    #[test]
    fn modern_version_placeholders_and_args() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/version_latest.json")).unwrap();
        let ctx = launch_context(
            Some(Resolution {
                width: 1280,
                height: 720,
            }),
            None,
            false,
        );
        let vars = build_placeholders(
            &v,
            &session(),
            &v.id,
            Path::new("/games/inst"),
            Path::new("/shared/assets"),
            Path::new("/tmp/natives"),
            "/cp/a.jar:/cp/b.jar",
            Some(Resolution {
                width: 1280,
                height: 720,
            }),
        );
        let args = build_game_args(&v, &ctx, &vars, None, false).unwrap();
        let get = |flag: &str| -> String {
            let i = args.iter().position(|a| a == flag).unwrap();
            args[i + 1].clone()
        };
        assert_eq!(get("--username"), "Steve");
        assert_eq!(get("--uuid"), "5627dd98-e6be-3c21-b8a8-e92344183641");
        assert_eq!(get("--accessToken"), "tok");
        assert_eq!(get("--gameDir"), "/games/inst");
        assert_eq!(get("--assetsDir"), "/shared/assets");
        assert_eq!(get("--assetIndex"), v.asset_index.as_ref().unwrap().id);
        assert_eq!(get("--versionType"), "release");
        assert_eq!(get("--clientId"), "cid");
        assert_eq!(get("--xuid"), "123");
        assert_eq!(get("--version"), v.id);
        assert!(args.contains(&"--width".to_string()));
        assert_eq!(get("--width"), "1280");
        assert_eq!(get("--height"), "720");
        assert!(!args.contains(&"--demo".to_string()));
        // No unresolved placeholders remain.
        assert!(args.iter().all(|a| !a.contains("${")));
    }

    #[test]
    fn jvm_args_include_memory_preset_logging_and_rules() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/version_latest.json")).unwrap();
        let ctx = launch_context(None, None, false);
        let vars = build_placeholders(
            &v,
            &session(),
            &v.id,
            Path::new("/g"),
            Path::new("/a"),
            Path::new("/n"),
            "/cp",
            None,
        );
        let args = build_jvm_args(
            &v,
            &ctx,
            &vars,
            "3072".parse().unwrap(),
            None,
            JvmPreset::Balanced,
            &["-Dcustom.flag=1 -Dother=2".to_string()],
            Some(("-Dlog4j.configurationFile=${path}", Path::new("/a/log.xml"))),
        );
        assert!(args.contains(&"-Xmx3072m".to_string()));
        assert!(args.contains(&"-Xms1024m".to_string()));
        assert!(args.contains(&"-XX:+UseG1GC".to_string()));
        assert!(args.contains(&"-Dlog4j.configurationFile=/a/log.xml".to_string()));
        assert!(args.contains(&"-Dcustom.flag=1".to_string()));
        assert!(args.contains(&"-Dother=2".to_string()));
        assert!(args.contains(&"-Djava.library.path=/n/java".to_string()));
        assert!(args.iter().all(|a| !a.contains("${")));
        // Preset flags are not duplicated.
        assert_eq!(args.iter().filter(|a| *a == "-XX:+UseG1GC").count(), 1);
    }

    #[test]
    fn macos_gets_start_on_first_thread_for_lwjgl3() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/version_latest.json")).unwrap();
        let mac = RuleContext::new(OsName::MacOs, crate::versions::rules::Arch::Arm64, "14.0");
        let vars = HashMap::new();
        let args = build_jvm_args(&v, &mac, &vars, 2048, None, JvmPreset::LowMemory, &[], None);
        assert_eq!(
            args.iter().filter(|a| *a == "-XstartOnFirstThread").count(),
            1
        );

        let old =
            VersionJson::parse(include_str!("../../tests/fixtures/version_1_8_9.json")).unwrap();
        let args = build_jvm_args(
            &old,
            &mac,
            &vars,
            1024,
            None,
            JvmPreset::LowMemory,
            &[],
            None,
        );
        assert!(!args.contains(&"-XstartOnFirstThread".to_string()));
    }

    #[test]
    fn legacy_version_game_args() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/version_1_8_9.json")).unwrap();
        let ctx = launch_context(None, None, false);
        let vars = build_placeholders(
            &v,
            &session(),
            "1.8.9",
            Path::new("/g"),
            Path::new("/a"),
            Path::new("/n"),
            "/cp",
            None,
        );
        let args = build_game_args(&v, &ctx, &vars, None, false).unwrap();
        assert!(args.contains(&"--userProperties".to_string()));
        let i = args.iter().position(|a| a == "--username").unwrap();
        assert_eq!(args[i + 1], "Steve");
        assert!(args.contains(&"{}".to_string())); // user_properties = {}
    }

    #[test]
    fn quick_play_requires_support() {
        let v =
            VersionJson::parse(include_str!("../../tests/fixtures/version_latest.json")).unwrap();
        let qp = QuickPlay::Multiplayer("play.example.org".into());
        let ctx = launch_context(None, Some(&qp), false);
        let vars = HashMap::new();
        let args = build_game_args(&v, &ctx, &vars, Some(&qp), false).unwrap();
        let i = args
            .iter()
            .position(|a| a == "--quickPlayMultiplayer")
            .unwrap();
        assert_eq!(args[i + 1], "play.example.org");

        let old =
            VersionJson::parse(include_str!("../../tests/fixtures/version_1_8_9.json")).unwrap();
        let ctx_old = launch_context(None, Some(&qp), false);
        assert!(build_game_args(&old, &ctx_old, &vars, Some(&qp), false).is_err());
        assert!(supports_quick_play(&v));
        assert!(!supports_quick_play(&old));
    }

    #[test]
    fn demo_flag_is_added() {
        let old =
            VersionJson::parse(include_str!("../../tests/fixtures/version_1_8_9.json")).unwrap();
        let ctx = launch_context(None, None, true);
        let mut vars = HashMap::new();
        vars.insert("user_properties".into(), "{}".into());
        let args = build_game_args(&old, &ctx, &vars, None, true).unwrap();
        assert!(args.contains(&"--demo".to_string()));
    }

    #[test]
    fn version_tuple_and_presets() {
        assert_eq!(version_tuple("1.20.4"), (1, 20, 4));
        assert_eq!(version_tuple("26.4.1"), (26, 4, 1));
        assert!(version_tuple("1.21") > version_tuple("1.20.6"));
        assert_eq!(JvmPreset::parse("low-memory"), JvmPreset::LowMemory);
        assert_eq!(JvmPreset::parse("weird"), JvmPreset::Balanced);
        assert_eq!(JvmPreset::Performance.id(), "performance");
        assert!(!JvmPreset::Balanced.flags().is_empty());
    }
}
