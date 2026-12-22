//! Edition extension point.
//!
//! An *edition* is a way to run Minecraft. "java" (vanilla Java Edition with
//! optional mod loaders), "horizon" (Minecraft Java Edition rewritten in
//! Rust, launched directly through the installed `horizon-client`) and
//! "bedrock" (the Windows Microsoft Store app, activated through the OS) are
//! the known editions. Bedrock is Windows-only.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::accounts::LaunchSession;
use crate::error::{LauncherError, Result};
use crate::events::ProgressSink;
use crate::instances::model::Instance;
use crate::launch::process::{ActivatedProcess, GameHandle};
use crate::service::Launcher;

pub mod bedrock;
pub mod horizon;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EditionVersion {
    pub id: String,
    pub name: String,
    /// "release" | "snapshot" | "ready" | "not-prepared" | ...
    pub kind: String,
    pub released_at: Option<String>,
}

/// Status of an edition shown in the UI.
///
/// - `implemented`: this build has a backend for the edition.
/// - `available`: the edition can be used right now (`state == "ready"`).
/// - `state`: `"ready"`, `"needs-setup"`, `"not-installed"` or `"coming-soon"`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EditionStatus {
    pub id: String,
    pub display_name: String,
    pub experimental: bool,
    pub available: bool,
    pub implemented: bool,
    pub state: String,
    pub detail: Option<String>,
    pub version: Option<String>,
    pub mc_version: Option<String>,
    pub game_path: Option<String>,
    pub resources_path: Option<String>,
    pub game_home: Option<String>,
}

/// One way to install and launch Minecraft. The launcher core only talks to
/// editions through this trait.
#[async_trait]
pub trait Edition: Send + Sync {
    /// Stable id: "java", "horizon", "bedrock".
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    async fn list_versions(&self) -> Result<Vec<EditionVersion>>;
    async fn install(&self, instance: &Instance, progress: ProgressSink) -> Result<()>;
    async fn launch(&self, instance: &Instance, session: LaunchSession) -> Result<GameHandle>;
}

/// Java Edition: the real implementation. It delegates to the launcher
/// service so install/launch behave exactly like the normal Play button.
pub struct JavaEdition {
    launcher: Arc<Launcher>,
}

impl JavaEdition {
    pub fn new(launcher: Arc<Launcher>) -> Self {
        Self { launcher }
    }
}

#[async_trait]
impl Edition for JavaEdition {
    fn id(&self) -> &'static str {
        "java"
    }

    fn display_name(&self) -> &'static str {
        "Minecraft: Java Edition"
    }

    async fn list_versions(&self) -> Result<Vec<EditionVersion>> {
        let manifest = self.launcher.manifest.get(false).await?;
        Ok(manifest
            .releases()
            .map(|v| EditionVersion {
                id: v.id.clone(),
                name: v.id.clone(),
                kind: v.kind.clone(),
                released_at: v.release_time.clone(),
            })
            .collect())
    }

    async fn install(&self, instance: &Instance, progress: ProgressSink) -> Result<()> {
        self.launcher
            .install_instance(
                &instance.id,
                progress,
                &format!("install-{}", instance.id),
                CancellationToken::new(),
            )
            .await?;
        Ok(())
    }

    async fn launch(&self, instance: &Instance, session: LaunchSession) -> Result<GameHandle> {
        let console = Arc::new(|_line: crate::launch::process::ConsoleLine| {});
        let launched = self
            .launcher
            .launch_with_session(
                &instance.id,
                session,
                crate::service::LaunchOptions::default(),
                console,
                ProgressSink::noop(),
                &format!("launch-{}", instance.id),
                CancellationToken::new(),
            )
            .await?;
        Ok(launched.process)
    }
}

fn not_implemented(id: &str) -> LauncherError {
    let message = match id {
        "horizon" => "Horizon edition is not included in this build.",
        "bedrock" => "Bedrock edition is coming soon.",
        other => return LauncherError::InvalidInput(format!("Unknown edition: {other}")),
    };
    LauncherError::Unsupported(message.to_string())
}

/// Horizon: direct launch of the installed `horizon-client` executable.
/// The actual detection and argument building live in [`horizon`].
#[cfg(feature = "horizon")]
pub struct HorizonEdition {
    launcher: Arc<Launcher>,
}

#[cfg(feature = "horizon")]
impl HorizonEdition {
    pub fn new(launcher: Arc<Launcher>) -> Self {
        Self { launcher }
    }
}

#[cfg(feature = "horizon")]
#[async_trait]
impl Edition for HorizonEdition {
    fn id(&self) -> &'static str {
        "horizon"
    }
    fn display_name(&self) -> &'static str {
        "Horizon"
    }
    async fn list_versions(&self) -> Result<Vec<EditionVersion>> {
        Ok(horizon::installed()
            .into_iter()
            .map(|install| EditionVersion {
                id: install.version.clone(),
                name: format!(
                    "Horizon {} (Minecraft {})",
                    install.version, install.mc_version
                ),
                kind: if install.prepared {
                    "ready".to_string()
                } else {
                    "not-prepared".to_string()
                },
                released_at: None,
            })
            .collect())
    }
    async fn install(&self, _instance: &Instance, _progress: ProgressSink) -> Result<()> {
        ensure_implemented("horizon")?;
        let install = horizon::detect().ok_or_else(horizon::not_ready_error)?;
        std::fs::create_dir_all(&install.game_home)?;
        Ok(())
    }
    async fn launch(&self, instance: &Instance, session: LaunchSession) -> Result<GameHandle> {
        let console = Arc::new(|_line: crate::launch::process::ConsoleLine| {});
        let launched = self
            .launcher
            .launch_with_session(
                &instance.id,
                session,
                crate::service::LaunchOptions::default(),
                console,
                ProgressSink::noop(),
                &format!("launch-{}", instance.id),
                CancellationToken::new(),
            )
            .await?;
        Ok(launched.process)
    }
}

/// Stub: Bedrock Edition (Windows only, Store packaging).
#[cfg(feature = "bedrock")]
pub struct BedrockEdition;

#[cfg(feature = "bedrock")]
#[async_trait]
impl Edition for BedrockEdition {
    fn id(&self) -> &'static str {
        "bedrock"
    }
    fn display_name(&self) -> &'static str {
        "Minecraft: Bedrock Edition"
    }
    async fn list_versions(&self) -> Result<Vec<EditionVersion>> {
        let install = bedrock::detect().ok_or_else(bedrock::not_installed_error)?;
        Ok(vec![EditionVersion {
            id: install.version.clone().unwrap_or_else(|| "bedrock".into()),
            name: install
                .version
                .clone()
                .unwrap_or_else(|| "Minecraft: Bedrock Edition".into()),
            kind: "ready".into(),
            released_at: None,
        }])
    }
    async fn install(&self, _instance: &Instance, _progress: ProgressSink) -> Result<()> {
        bedrock::detect()
            .map(|_| ())
            .ok_or_else(bedrock::not_installed_error)
    }
    async fn launch(&self, _instance: &Instance, _session: LaunchSession) -> Result<GameHandle> {
        let install = bedrock::detect().ok_or_else(bedrock::not_installed_error)?;
        let pid = bedrock::activate(&install)?;
        Ok(GameHandle::Activated(ActivatedProcess {
            pid: Some(pid),
            command_preview: format!("Activate {}", install.aumid),
            started: std::time::Instant::now(),
        }))
    }
}

fn java_status() -> EditionStatus {
    EditionStatus {
        id: "java".into(),
        display_name: "Minecraft: Java Edition".into(),
        experimental: false,
        available: true,
        implemented: true,
        state: "ready".into(),
        detail: None,
        version: None,
        mc_version: None,
        game_path: None,
        resources_path: None,
        game_home: None,
    }
}

fn paths_from(
    install: &horizon::HorizonInstall,
) -> (Option<String>, Option<String>, Option<String>) {
    (
        Some(install.game.to_string_lossy().to_string()),
        Some(install.resources.to_string_lossy().to_string()),
        Some(install.game_home.to_string_lossy().to_string()),
    )
}

#[cfg(feature = "horizon")]
fn horizon_status() -> EditionStatus {
    let installed = horizon::installed();
    if let Some(install) = installed.iter().find(|install| install.prepared) {
        let (game_path, resources_path, game_home) = paths_from(install);
        return EditionStatus {
            id: "horizon".into(),
            display_name: "Horizon".into(),
            experimental: true,
            available: true,
            implemented: true,
            state: "ready".into(),
            detail: Some(format!(
                "Horizon {} · Minecraft {}",
                install.version, install.mc_version
            )),
            version: Some(install.version.clone()),
            mc_version: Some(install.mc_version.clone()),
            game_path,
            resources_path,
            game_home,
        };
    }
    if let Some(latest) = installed.first() {
        let (game_path, resources_path, game_home) = paths_from(latest);
        return EditionStatus {
            id: "horizon".into(),
            display_name: "Horizon".into(),
            experimental: true,
            available: false,
            implemented: true,
            state: "needs-setup".into(),
            detail: Some(format!(
                "Horizon {} needs its resources prepared once in the Horizon launcher.",
                latest.version
            )),
            version: Some(latest.version.clone()),
            mc_version: Some(latest.mc_version.clone()),
            game_path,
            resources_path,
            game_home,
        };
    }
    EditionStatus {
        id: "horizon".into(),
        display_name: "Horizon".into(),
        experimental: true,
        available: false,
        implemented: true,
        state: "not-installed".into(),
        detail: Some(
            "Install Horizon with its launcher and press Play once to prepare its resources."
                .into(),
        ),
        version: None,
        mc_version: None,
        game_path: None,
        resources_path: None,
        game_home: None,
    }
}

#[cfg(not(feature = "horizon"))]
fn horizon_status() -> EditionStatus {
    EditionStatus {
        id: "horizon".into(),
        display_name: "Horizon".into(),
        experimental: true,
        available: false,
        implemented: false,
        state: "coming-soon".into(),
        detail: Some("This build was compiled without Horizon support.".into()),
        version: None,
        mc_version: None,
        game_path: None,
        resources_path: None,
        game_home: None,
    }
}

fn bedrock_status() -> EditionStatus {
    let supported = cfg!(all(windows, feature = "bedrock"));
    if supported {
        if let Some(install) = bedrock::detect() {
            return EditionStatus {
                id: "bedrock".into(),
                display_name: "Minecraft: Bedrock Edition".into(),
                experimental: true,
                available: true,
                implemented: true,
                state: "ready".into(),
                detail: Some(match &install.version {
                    Some(version) => {
                        format!("Minecraft: Bedrock Edition {version} from the Microsoft Store")
                    }
                    None => "Minecraft: Bedrock Edition from the Microsoft Store".into(),
                }),
                version: install.version,
                mc_version: None,
                game_path: None,
                resources_path: None,
                game_home: None,
            };
        }
    }
    EditionStatus {
        id: "bedrock".into(),
        display_name: "Minecraft: Bedrock Edition".into(),
        experimental: true,
        available: false,
        implemented: supported,
        state: if supported {
            "not-installed"
        } else {
            "coming-soon"
        }
        .into(),
        detail: Some(if !cfg!(windows) {
            "Bedrock Edition runs only on Windows.".into()
        } else if !cfg!(feature = "bedrock") {
            "This build was compiled without Bedrock support.".into()
        } else {
            "Install Minecraft: Bedrock Edition from the Microsoft Store (or the Xbox app), then press Recheck."
                .into()
        }),
        version: None,
        mc_version: None,
        game_path: None,
        resources_path: None,
        game_home: None,
    }
}

/// Status metadata for every edition known to the launcher.
pub fn edition_catalog() -> Vec<EditionStatus> {
    vec![java_status(), horizon_status(), bedrock_status()]
}

/// Ensure an edition has a backend in this build.
pub fn ensure_implemented(edition_id: &str) -> Result<()> {
    match edition_id {
        "java" => Ok(()),
        "horizon" if cfg!(feature = "horizon") => Ok(()),
        "bedrock" if cfg!(all(windows, feature = "bedrock")) => Ok(()),
        "bedrock" if !cfg!(windows) => Err(bedrock::unsupported_error()),
        "horizon" | "bedrock" => Err(not_implemented(edition_id)),
        other => Err(LauncherError::InvalidInput(format!(
            "Unknown edition: {other}"
        ))),
    }
}

/// Backwards-compatible helper used by the service.
pub fn unsupported_edition(edition_id: &str) -> Result<()> {
    ensure_implemented(edition_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_java_horizon_and_bedrock() {
        let catalog = edition_catalog();
        assert_eq!(catalog.len(), 3);
        assert_eq!(catalog[0].id, "java");
        assert!(catalog[0].implemented);
        assert!(catalog[0].available);
        assert_eq!(catalog[0].state, "ready");
        assert!(!catalog[0].experimental);

        let horizon = catalog.iter().find(|e| e.id == "horizon").unwrap();
        assert!(horizon.experimental);
        assert_eq!(horizon.implemented, cfg!(feature = "horizon"));
        if cfg!(feature = "horizon") {
            assert!(matches!(
                horizon.state.as_str(),
                "ready" | "needs-setup" | "not-installed"
            ));
            assert_eq!(horizon.available, horizon.state == "ready");
        } else {
            assert_eq!(horizon.state, "coming-soon");
            assert!(!horizon.available);
        }

        let bedrock = catalog.iter().find(|e| e.id == "bedrock").unwrap();
        assert_eq!(bedrock.implemented, cfg!(all(windows, feature = "bedrock")));
        if cfg!(all(windows, feature = "bedrock")) {
            assert!(matches!(bedrock.state.as_str(), "ready" | "not-installed"));
            assert_eq!(bedrock.available, bedrock.state == "ready");
        } else {
            assert!(!bedrock.available);
            assert_eq!(bedrock.state, "coming-soon");
        }
    }

    #[test]
    fn java_is_supported_and_bedrock_follows_platform() {
        assert!(ensure_implemented("java").is_ok());
        if cfg!(feature = "horizon") {
            assert!(ensure_implemented("horizon").is_ok());
        } else {
            let err = ensure_implemented("horizon").unwrap_err();
            assert!(err.to_string().contains("not included"));
        }
        let bedrock = ensure_implemented("bedrock");
        if cfg!(all(windows, feature = "bedrock")) {
            assert!(bedrock.is_ok());
        } else {
            assert!(bedrock.is_err());
        }
        let err = ensure_implemented("nope").unwrap_err();
        assert!(err.to_string().contains("Unknown edition"));
    }
}
