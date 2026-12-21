//! Version JSON model (both `arguments` and legacy `minecraftArguments`),
//! argument expansion, and `inheritsFrom` merging.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};
use crate::versions::rules::{evaluate_rules, Rule, RuleContext};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    pub component: Option<String>,
    pub major_version: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    #[serde(default)]
    pub client_mappings: Option<Artifact>,
    #[serde(default)]
    pub server: Option<Artifact>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub total_size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct ExtractRules {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<std::collections::BTreeMap<String, Artifact>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    /// Legacy native classifier map, e.g. `{"windows": "natives-windows"}`.
    #[serde(default)]
    pub natives: Option<std::collections::BTreeMap<String, String>>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub extract: Option<ExtractRules>,
    /// Maven repository root for libraries that have no `downloads` block
    /// (Fabric, Quilt, Forge meta).
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum ArgumentValue {
    One(String),
    Many(Vec<String>),
}

impl ArgumentValue {
    pub fn iter(&self) -> Box<dyn Iterator<Item = &str> + '_> {
        match self {
            ArgumentValue::One(s) => Box::new(std::iter::once(s.as_str())),
            ArgumentValue::Many(v) => Box::new(v.iter().map(|s| s.as_str())),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Option<Vec<Rule>>,
        value: ArgumentValue,
    },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
    /// Present in newer versions (26.x+); kept so the JSON round-trips.
    #[serde(
        rename = "default-user-jvm",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub default_user_jvm: Vec<Argument>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LoggingFile {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LoggingConfig {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assets: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub downloads: Option<VersionDownloads>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_version: Option<JavaVersion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libraries: Option<Vec<Library>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arguments: Option<Arguments>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minecraft_arguments: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logging: Option<LoggingConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compliance_level: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_launcher_version: Option<u32>,
}

impl VersionJson {
    pub fn parse(text: &str) -> Result<Self> {
        let v: VersionJson = serde_json::from_str(text)?;
        if v.id.trim().is_empty() {
            return Err(LauncherError::InvalidInput(
                "version JSON has no id".to_string(),
            ));
        }
        Ok(v)
    }

    pub fn libraries(&self) -> &[Library] {
        self.libraries.as_deref().unwrap_or(&[])
    }

    /// True when the version uses the modern `arguments` object.
    pub fn uses_modern_arguments(&self) -> bool {
        self.arguments
            .as_ref()
            .map(|a| !a.game.is_empty() || !a.jvm.is_empty())
            .unwrap_or(false)
    }
}

/// Merge a child version into its parent (`inheritsFrom`).
///
/// - libraries: child first, then parent (duplicates are resolved in favour of
///   the child when resolving; see `libraries::resolve_libraries`)
/// - game/jvm arguments: parent first, then child
/// - `minecraftArguments`: child overrides parent
/// - main class, asset index, assets, java version, downloads, logging: child
///   overrides when present
pub fn merge_versions(parent: &VersionJson, child: &VersionJson) -> VersionJson {
    let parent_args = parent.arguments.clone().unwrap_or_default();
    let child_args = child.arguments.clone().unwrap_or_default();
    let mut game = parent_args.game;
    game.extend(child_args.game);
    let mut jvm = parent_args.jvm;
    jvm.extend(child_args.jvm);
    let mut default_user_jvm = parent_args.default_user_jvm;
    default_user_jvm.extend(child_args.default_user_jvm);
    let arguments = if game.is_empty() && jvm.is_empty() && default_user_jvm.is_empty() {
        None
    } else {
        Some(Arguments {
            game,
            jvm,
            default_user_jvm,
        })
    };

    let mut libraries = child.libraries.clone().unwrap_or_default();
    libraries.extend(parent.libraries.clone().unwrap_or_default());

    let child_has_arg_obj = child
        .arguments
        .as_ref()
        .map(|a| !a.game.is_empty() || !a.jvm.is_empty())
        .unwrap_or(false);

    VersionJson {
        id: child.id.clone(),
        kind: child.kind.clone().or_else(|| parent.kind.clone()),
        inherits_from: None,
        jar: child.jar.clone().or_else(|| parent.jar.clone()),
        main_class: child
            .main_class
            .clone()
            .or_else(|| parent.main_class.clone()),
        assets: child.assets.clone().or_else(|| parent.assets.clone()),
        asset_index: child
            .asset_index
            .clone()
            .or_else(|| parent.asset_index.clone()),
        downloads: child.downloads.clone().or_else(|| parent.downloads.clone()),
        java_version: child
            .java_version
            .clone()
            .or_else(|| parent.java_version.clone()),
        libraries: if libraries.is_empty() {
            None
        } else {
            Some(libraries)
        },
        arguments: if child_has_arg_obj || arguments.is_some() {
            arguments
        } else {
            None
        },
        minecraft_arguments: child
            .minecraft_arguments
            .clone()
            .or_else(|| parent.minecraft_arguments.clone()),
        logging: child.logging.clone().or_else(|| parent.logging.clone()),
        compliance_level: child.compliance_level.or(parent.compliance_level),
        release_time: child
            .release_time
            .clone()
            .or_else(|| parent.release_time.clone()),
        time: child.time.clone().or_else(|| parent.time.clone()),
        minimum_launcher_version: child
            .minimum_launcher_version
            .or(parent.minimum_launcher_version),
    }
}

/// Replace `${key}` placeholders using `vars`. Unknown placeholders are left
/// untouched so problems are visible in the console log.
pub fn substitute(template: &str, vars: &HashMap<String, String>) -> String {
    let mut out = String::with_capacity(template.len());
    let bytes = template.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'$' && i + 1 < bytes.len() && bytes[i + 1] == b'{' {
            if let Some(end) = template[i + 2..].find('}') {
                let key = &template[i + 2..i + 2 + end];
                if let Some(value) = vars.get(key) {
                    out.push_str(value);
                    i = i + 2 + end + 1;
                    continue;
                }
            }
        }
        let ch = template[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Expand an argument list: evaluate rules for conditional entries and
/// substitute placeholders.
pub fn expand_arguments(
    args: &[Argument],
    ctx: &RuleContext,
    vars: &HashMap<String, String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for arg in args {
        match arg {
            Argument::Plain(s) => out.push(substitute(s, vars)),
            Argument::Conditional { rules, value } => {
                let rules = rules.as_deref().unwrap_or(&[]);
                if evaluate_rules(rules, ctx) {
                    for item in value.iter() {
                        out.push(substitute(item, vars));
                    }
                }
            }
        }
    }
    out
}

/// Game arguments from either the modern `arguments.game` list or the legacy
/// `minecraftArguments` string.
pub fn game_arguments(
    version: &VersionJson,
    ctx: &RuleContext,
    vars: &HashMap<String, String>,
) -> Result<Vec<String>> {
    if let Some(args) = &version.arguments {
        if !args.game.is_empty() {
            return Ok(expand_arguments(&args.game, ctx, vars));
        }
    }
    if let Some(legacy) = &version.minecraft_arguments {
        return Ok(legacy
            .split_whitespace()
            .map(|tok| substitute(tok, vars))
            .collect());
    }
    Err(LauncherError::InvalidInput(format!(
        "version {} has no game arguments",
        version.id
    )))
}

/// JVM arguments declared by the version JSON, after rule evaluation and
/// placeholder substitution.
pub fn jvm_arguments(
    version: &VersionJson,
    ctx: &RuleContext,
    vars: &HashMap<String, String>,
) -> Vec<String> {
    match &version.arguments {
        Some(args) => expand_arguments(&args.jvm, ctx, vars),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::versions::rules::{Arch, OsName};

    fn ctx(win: bool) -> RuleContext {
        if win {
            RuleContext::new(OsName::Windows, Arch::X86_64, "10.0.26100")
        } else {
            RuleContext::new(OsName::Linux, Arch::X86_64, "6.8")
        }
    }

    #[test]
    fn parses_latest_fixture() {
        let raw = include_str!("../../tests/fixtures/version_latest.json");
        let v = VersionJson::parse(raw).unwrap();
        assert!(v.uses_modern_arguments());
        assert!(v.main_class.is_some());
        assert!(v.asset_index.is_some());
        assert!(v.java_version.is_some());
        assert!(!v.libraries().is_empty());
        assert!(v.minecraft_arguments.is_none());
    }

    #[test]
    fn parses_legacy_fixture() {
        let raw = include_str!("../../tests/fixtures/version_1_8_9.json");
        let v = VersionJson::parse(raw).unwrap();
        assert_eq!(v.id, "1.8.9");
        assert!(!v.uses_modern_arguments());
        assert!(v
            .minecraft_arguments
            .as_ref()
            .unwrap()
            .contains("${auth_player_name}"));
        assert_eq!(v.asset_index.as_ref().unwrap().id, "1.8");
        assert!(v.libraries().iter().any(|l| l.natives.is_some()));
    }

    #[test]
    fn parses_fabric_profile() {
        let raw = include_str!("../../tests/fixtures/fabric_profile.json");
        let v = VersionJson::parse(raw).unwrap();
        assert_eq!(v.inherits_from.as_deref(), Some("1.21.1"));
        assert_eq!(
            v.main_class.as_deref(),
            Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
        );
        assert!(v.libraries().iter().all(|l| l.url.is_some()));
    }

    #[test]
    fn substitutes_known_placeholders_only() {
        let mut vars = HashMap::new();
        vars.insert("auth_player_name".to_string(), "Steve".to_string());
        vars.insert("game_directory".to_string(), "/games/my world".to_string());
        assert_eq!(
            substitute("--username ${auth_player_name}", &vars),
            "--username Steve"
        );
        assert_eq!(substitute("${game_directory}", &vars), "/games/my world");
        assert_eq!(substitute("${unknown}", &vars), "${unknown}");
        assert_eq!(substitute("no placeholders", &vars), "no placeholders");
        assert_eq!(substitute("${a", &vars), "${a");
    }

    #[test]
    fn expands_conditional_args() {
        let args = vec![
            Argument::Plain("--username".into()),
            Argument::Plain("${auth_player_name}".into()),
            serde_json::from_str(r#"{"rules":[{"action":"allow","features":{"has_custom_resolution":true}}],"value":["--width","${resolution_width}"]}"#).unwrap(),
            serde_json::from_str(r#"{"rules":[{"action":"allow","os":{"name":"osx"}}],"value":"-XstartOnFirstThread"}"#).unwrap(),
        ];
        let mut vars = HashMap::new();
        vars.insert("auth_player_name".into(), "Alex".into());
        vars.insert("resolution_width".into(), "1280".into());
        let linux = expand_arguments(&args, &ctx(false), &vars);
        assert_eq!(linux, vec!["--username", "Alex"]);
        let win = expand_arguments(
            &args,
            &ctx(true).with_feature("has_custom_resolution", true),
            &vars,
        );
        assert_eq!(win, vec!["--username", "Alex", "--width", "1280"]);
        let mac = RuleContext::new(OsName::MacOs, Arch::Arm64, "14.0");
        let mac_args = expand_arguments(&args, &mac, &vars);
        assert_eq!(mac_args, vec!["--username", "Alex", "-XstartOnFirstThread"]);
        // osx rule emits -XstartOnFirstThread only on macOS
        let mac_args = expand_arguments(&args[3..], &mac, &vars);
        assert_eq!(mac_args, vec!["-XstartOnFirstThread"]);
    }

    #[test]
    fn legacy_game_arguments_are_substituted() {
        let raw = include_str!("../../tests/fixtures/version_1_8_9.json");
        let v = VersionJson::parse(raw).unwrap();
        let mut vars = HashMap::new();
        vars.insert("auth_player_name".into(), "Steve".into());
        let args = game_arguments(&v, &ctx(true), &vars).unwrap();
        let idx = args.iter().position(|a| a == "--username").unwrap();
        assert_eq!(args[idx + 1], "Steve");
    }

    #[test]
    fn merge_child_overrides_parent() {
        let parent_raw = include_str!("../../tests/fixtures/version_1_8_9.json");
        let parent = VersionJson::parse(parent_raw).unwrap();
        let child: VersionJson = serde_json::from_str(
            r#"{
                "id": "fabric-loader-0.15-1.8.9",
                "inheritsFrom": "1.8.9",
                "mainClass": "net.fabricmc.loader.impl.launch.knot.KnotClient",
                "libraries": [{"name": "net.fabricmc:tiny-mappings-parser:0.3.0", "url": "https://maven.fabricmc.net/"}],
                "arguments": {"game": [], "jvm": ["-DFabricMcEmu=net.minecraft.client.main.Main"]}
            }"#,
        )
        .unwrap();
        let merged = merge_versions(&parent, &child);
        assert_eq!(merged.id, "fabric-loader-0.15-1.8.9");
        assert_eq!(
            merged.main_class.as_deref(),
            Some("net.fabricmc.loader.impl.launch.knot.KnotClient")
        );
        assert_eq!(merged.asset_index.as_ref().unwrap().id, "1.8");
        assert_eq!(merged.libraries().len(), parent.libraries().len() + 1);
        assert_eq!(
            merged.libraries()[0].name,
            "net.fabricmc:tiny-mappings-parser:0.3.0"
        );
        let jvm = jvm_arguments(&merged, &ctx(true), &HashMap::new());
        assert_eq!(jvm, vec!["-DFabricMcEmu=net.minecraft.client.main.Main"]);
        assert!(merged.minecraft_arguments.is_some());
        assert!(merged.downloads.is_some());
        assert!(merged.inherits_from.is_none());
    }

    #[test]
    fn merge_arguments_parent_then_child() {
        let parent: VersionJson = serde_json::from_str(
            r#"{"id":"p","mainClass":"P","arguments":{"game":["--username","${auth_player_name}"],"jvm":["-Xmx1G"]},"libraries":[{"name":"a:b:1"}]}"#,
        )
        .unwrap();
        let child: VersionJson = serde_json::from_str(
            r#"{"id":"c","inheritsFrom":"p","arguments":{"game":["--extra"],"jvm":["-Dchild=1"]},"libraries":[{"name":"c:d:1"}]}"#,
        )
        .unwrap();
        let merged = merge_versions(&parent, &child);
        let args = merged.arguments.as_ref().unwrap();
        assert_eq!(args.game.len(), 3);
        assert_eq!(
            args.jvm,
            vec![
                serde_json::from_str::<Argument>("\"-Xmx1G\"").unwrap(),
                serde_json::from_str::<Argument>("\"-Dchild=1\"").unwrap()
            ]
        );
        assert_eq!(
            merged
                .libraries()
                .iter()
                .map(|l| l.name.as_str())
                .collect::<Vec<_>>(),
            vec!["c:d:1", "a:b:1"]
        );
    }
}
