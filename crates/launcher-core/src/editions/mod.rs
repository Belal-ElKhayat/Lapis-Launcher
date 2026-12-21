//! Edition extension point.
//!
//! An *edition* is a way to run Minecraft. "java" (vanilla Java Edition with
//! optional mod loaders) is fully implemented. Horizon and Bedrock are stubs
//! behind cargo features until their backends exist.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

use crate::accounts::LaunchSession;
use crate::error::{LauncherError, Result};
use crate::events::ProgressSink;
use crate::instances::model::Instance;
use crate::launch::process::GameProcess;
use crate::service::Launcher;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EditionVersion {
    pub id: String,
    pub name: String,
    /// "release" | "snapshot" | ...
    pub kind: String,
    pub released_at: Option<String>,
}

/// One way to install and launch Minecraft. The launcher core only talks to
/// editions through this trait.
#[async_trait]
pub trait Edition: Send + Sync {
    /// Stable id: "java", later "horizon", "bedrock".
    fn id(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    async fn list_versions(&self) -> Result<Vec<EditionVersion>>;
    async fn install(&self, instance: &Instance, progress: ProgressSink) -> Result<()>;
    async fn launch(&self, instance: &Instance, session: LaunchSession) -> Result<GameProcess>;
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

    async fn launch(&self, instance: &Instance, session: LaunchSession) -> Result<GameProcess> {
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
    let name = match id {
        "horizon" => "Horizon",
        "bedrock" => "Bedrock",
        _ => id,
    };
    LauncherError::Unsupported(format!("{name} edition is not implemented yet."))
}

/// Stub: Horizon, an unofficial Rust reimplementation of Java Edition.
/// See docs/ARCHITECTURE.md for what it would need.
#[cfg(feature = "horizon")]
pub struct HorizonEdition;

#[cfg(feature = "horizon")]
#[async_trait]
impl Edition for HorizonEdition {
    fn id(&self) -> &'static str {
        "horizon"
    }
    fn display_name(&self) -> &'static str {
        "Horizon (unofficial)"
    }
    async fn list_versions(&self) -> Result<Vec<EditionVersion>> {
        Err(not_implemented("horizon"))
    }
    async fn install(&self, _instance: &Instance, _progress: ProgressSink) -> Result<()> {
        Err(not_implemented("horizon"))
    }
    async fn launch(&self, _instance: &Instance, _session: LaunchSession) -> Result<GameProcess> {
        Err(not_implemented("horizon"))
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
        Err(not_implemented("bedrock"))
    }
    async fn install(&self, _instance: &Instance, _progress: ProgressSink) -> Result<()> {
        Err(not_implemented("bedrock"))
    }
    async fn launch(&self, _instance: &Instance, _session: LaunchSession) -> Result<GameProcess> {
        Err(not_implemented("bedrock"))
    }
}

/// Metadata for the UI: (id, display name, experimental, compiled in).
pub fn edition_catalog() -> Vec<(&'static str, &'static str, bool, bool)> {
    let mut out = vec![("java", "Minecraft: Java Edition", false, true)];
    #[cfg(feature = "horizon")]
    out.push(("horizon", "Horizon (unofficial)", true, true));
    #[cfg(not(feature = "horizon"))]
    out.push(("horizon", "Horizon (unofficial)", true, false));
    #[cfg(feature = "bedrock")]
    out.push(("bedrock", "Minecraft: Bedrock Edition", true, true));
    #[cfg(not(feature = "bedrock"))]
    out.push(("bedrock", "Minecraft: Bedrock Edition", true, false));
    out
}

/// Helper used by the UI when someone picks an unfinished edition: always
/// returns the friendly "not implemented yet" error for non-Java editions.
pub fn unsupported_edition(edition_id: &str) -> Result<()> {
    match edition_id {
        "java" => Ok(()),
        other => Err(not_implemented(other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_java_and_experimental() {
        let catalog = edition_catalog();
        assert_eq!(catalog[0].0, "java");
        assert!(!catalog[0].2);
        assert!(catalog.iter().any(|e| e.0 == "horizon" && e.2));
        assert!(catalog.iter().any(|e| e.0 == "bedrock" && e.2));
    }

    #[test]
    fn java_is_supported_others_are_not_yet() {
        assert!(unsupported_edition("java").is_ok());
        let err = unsupported_edition("horizon").unwrap_err();
        assert!(err.to_string().contains("not implemented yet"));
        let err = unsupported_edition("bedrock").unwrap_err();
        assert!(err.to_string().contains("not implemented yet"));
    }
}
