//! Service-level tests that need no network: version resolution with
//! `inheritsFrom`, instance creation and settings.

use std::sync::Arc;

use launcher_core::db::Database;
use launcher_core::instances::model::LoaderKind;
use launcher_core::paths::AppPaths;
use launcher_core::service::CreateInstanceRequest;
use launcher_core::time::now_unix;
use launcher_core::Launcher;

const MANIFEST: &str = include_str!("fixtures/version_manifest_v2.json");
const V1_8_9: &str = include_str!("fixtures/version_1_8_9.json");

fn launcher() -> (tempfile::TempDir, Launcher) {
    let dir = tempfile::tempdir().unwrap();
    let paths = AppPaths::from_root(dir.path());
    paths.ensure().unwrap();
    // Fresh manifest cache so no network request is made.
    std::fs::write(
        paths.meta_cache_dir().join("version_manifest_v2.json"),
        MANIFEST,
    )
    .unwrap();
    std::fs::write(
        paths.meta_cache_dir().join("version_manifest_v2.meta.json"),
        format!(r#"{{"etag":"\"fixture\"","fetched_at":{}}}"#, now_unix()),
    )
    .unwrap();
    // Local vanilla 1.8.9 JSON (as if it had been downloaded before).
    let vdir = paths.version_dir("1.8.9");
    std::fs::create_dir_all(&vdir).unwrap();
    std::fs::write(vdir.join("1.8.9.json"), V1_8_9).unwrap();

    let db = Arc::new(Database::open_in_memory().unwrap());
    let launcher = Launcher::new(paths, db).unwrap();
    (dir, launcher)
}

#[tokio::test]
async fn resolves_local_version_from_cached_manifest() {
    let (_dir, launcher) = launcher();
    let versions = launcher.list_versions(false, false).await.unwrap();
    assert!(versions.iter().any(|v| v.id == "1.8.9"));
    assert!(!versions.is_empty());

    let resolved = launcher.resolve_version("1.8.9", false).await.unwrap();
    assert_eq!(resolved.jar_id, "1.8.9");
    assert_eq!(resolved.json.id, "1.8.9");
    assert_eq!(
        resolved.json.main_class.as_deref(),
        Some("net.minecraft.client.main.Main")
    );
    assert!(resolved.json.minecraft_arguments.is_some());
}

#[tokio::test]
async fn merges_child_loader_version_with_parent() {
    let (_dir, launcher) = launcher();
    let child = r#"{
        "id": "fabric-loader-0.15.11-1.8.9",
        "inheritsFrom": "1.8.9",
        "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
        "libraries": [
            {"name": "net.fabricmc:tiny-mappings-parser:0.3.0", "url": "https://maven.fabricmc.net/"}
        ],
        "arguments": {"game": [], "jvm": ["-DFabricMcEmu=net.minecraft.client.main.Main"]}
    }"#;
    let cdir = launcher.paths.version_dir("fabric-loader-0.15.11-1.8.9");
    std::fs::create_dir_all(&cdir).unwrap();
    std::fs::write(cdir.join("fabric-loader-0.15.11-1.8.9.json"), child).unwrap();

    let resolved = launcher
        .resolve_version("fabric-loader-0.15.11-1.8.9", false)
        .await
        .unwrap();
    assert_eq!(resolved.requested_id, "fabric-loader-0.15.11-1.8.9");
    assert_eq!(resolved.jar_id, "1.8.9");
    assert_eq!(
        resolved.json.main_class.as_deref(),
        Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
    );
    assert_eq!(resolved.json.asset_index.as_ref().unwrap().id, "1.8");
    assert_eq!(resolved.json.libraries().len(), 38);
    assert_eq!(
        resolved.json.libraries()[0].name,
        "net.fabricmc:tiny-mappings-parser:0.3.0"
    );
    let args = resolved.json.arguments.as_ref().unwrap();
    assert_eq!(args.jvm.len(), 1);
    assert!(resolved.json.minecraft_arguments.is_some());
    assert!(resolved.json.downloads.is_some());
}

#[tokio::test]
async fn unknown_version_is_not_found() {
    let (_dir, launcher) = launcher();
    let err = launcher
        .resolve_version("1.0-does-not-exist", false)
        .await
        .unwrap_err();
    assert!(matches!(err, launcher_core::LauncherError::NotFound(_)));
    let err = launcher
        .resolve_version("../evil", false)
        .await
        .unwrap_err();
    assert!(matches!(err, launcher_core::LauncherError::InvalidInput(_)));
}

#[test]
fn creates_instances_with_defaults_from_settings() {
    let (_dir, launcher) = launcher();
    let mut settings = launcher.settings().unwrap();
    settings.default_memory_mb = 3072;
    settings.jvm_preset = "low-memory".into();
    launcher.update_settings(settings).unwrap();

    let inst = launcher
        .create_instance(CreateInstanceRequest {
            edition: None,
            name: "Fabric Test".into(),
            mc_version: "1.8.9".into(),
            loader: LoaderKind::Fabric,
            loader_version: Some("0.15.11".into()),
            icon: Some("gem".into()),
            accent: Some("#3b6cff".into()),
            memory_mb: None,
            jvm_preset: None,
            group: Some("Testing".into()),
        })
        .unwrap();
    assert_eq!(inst.memory_mb, 3072);
    assert_eq!(inst.jvm_preset, "low-memory");
    assert_eq!(inst.loader, LoaderKind::Fabric);
    assert_eq!(inst.loader_version.as_deref(), Some("0.15.11"));
    assert_eq!(inst.group.as_deref(), Some("Testing"));
    assert!(inst.game_dir(&launcher.paths).is_dir());

    let listed = launcher.instances.list().unwrap();
    assert_eq!(listed.len(), 1);

    assert!(launcher
        .create_instance(CreateInstanceRequest {
            name: "  ".into(),
            mc_version: "1.8.9".into(),
            ..Default::default()
        })
        .is_err());
    assert!(launcher
        .create_instance(CreateInstanceRequest {
            name: "Bad".into(),
            mc_version: "../1.8.9".into(),
            ..Default::default()
        })
        .is_err());
}

#[test]
fn edition_catalog_and_ms_config() {
    let (_dir, launcher) = launcher();
    let catalog = launcher.edition_catalog();
    assert_eq!(catalog[0].id, "java");
    assert!(catalog[0].implemented);
    assert_eq!(catalog[0].state, "ready");
    // Horizon is experimental, compiled in by default, and reports whether a
    // prepared install was detected on this machine.
    let horizon = catalog.iter().find(|e| e.id == "horizon").unwrap();
    assert!(horizon.experimental);
    assert!(horizon.implemented);
    assert!(matches!(
        horizon.state.as_str(),
        "ready" | "needs-setup" | "not-installed"
    ));
    assert_eq!(horizon.available, horizon.state == "ready");
    let bedrock = catalog.iter().find(|e| e.id == "bedrock").unwrap();
    if cfg!(all(windows, feature = "bedrock")) {
        assert!(bedrock.implemented);
        assert!(matches!(bedrock.state.as_str(), "ready" | "not-installed"));
        assert_eq!(bedrock.available, bedrock.state == "ready");
    } else {
        assert!(!bedrock.available);
        assert_eq!(bedrock.state, "coming-soon");
    }
    // Without LAPIS_MS_CLIENT_ID the client id is missing.
    if std::env::var("LAPIS_MS_CLIENT_ID").is_err() {
        assert!(!launcher.ms_client_configured());
    }
}
