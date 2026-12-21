//! Rule evaluation for libraries and arguments.
//!
//! A rule list is evaluated in order. The first rule that matches sets the
//! outcome to its action ("allow" or "disallow"); later rules can override it.
//! An empty rule list always allows.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OsName {
    Windows,
    MacOs,
    Linux,
}

impl OsName {
    /// Name used inside Mojang rule JSON ("windows", "osx", "linux").
    pub fn rule_name(self) -> &'static str {
        match self {
            OsName::Windows => "windows",
            OsName::MacOs => "osx",
            OsName::Linux => "linux",
        }
    }

    /// Name used in Mojang runtime manifests and Adoptium queries.
    pub fn runtime_platform(self, arch: Arch) -> &'static str {
        match (self, arch) {
            (OsName::Windows, Arch::X86_64) => "windows-x64",
            (OsName::Windows, Arch::Arm64) => "windows-arm64",
            (OsName::Windows, Arch::X86) => "windows-x86",
            (OsName::MacOs, Arch::X86_64) => "mac-os",
            (OsName::MacOs, Arch::Arm64) => "mac-os-arm64",
            (OsName::MacOs, Arch::X86) => "mac-os",
            (OsName::Linux, Arch::X86_64) => "linux",
            (OsName::Linux, Arch::Arm64) => "linux-arm64",
            (OsName::Linux, Arch::X86) => "linux-i386",
        }
    }

    pub fn exe_suffix(self) -> &'static str {
        match self {
            OsName::Windows => ".exe",
            _ => "",
        }
    }

    pub fn from_rule_name(name: &str) -> Option<Self> {
        match name {
            "windows" => Some(OsName::Windows),
            "osx" | "macos" => Some(OsName::MacOs),
            "linux" => Some(OsName::Linux),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Arch {
    X86,
    X86_64,
    Arm64,
}

impl Arch {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s {
            "x86" | "i386" | "i686" => Some(Arch::X86),
            "x86_64" | "amd64" | "x64" => Some(Arch::X86_64),
            "arm64" | "aarch64" => Some(Arch::Arm64),
            _ => None,
        }
    }

    pub fn rule_matches(self, rule_arch: &str) -> bool {
        match rule_arch {
            "x86" => self == Arch::X86,
            "x86_64" | "amd64" => self == Arch::X86_64,
            "arm64" | "aarch64" => self == Arch::Arm64,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VersionRange {
    pub min: Option<String>,
    pub max: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OsRule {
    pub name: Option<String>,
    pub version: Option<String>,
    pub arch: Option<String>,
    /// Newer manifests use numeric ranges (e.g. Windows 10.0.17134+).
    pub version_range: Option<VersionRange>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<OsRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<HashMap<String, bool>>,
}

/// Everything a rule can depend on.
#[derive(Clone, Debug)]
pub struct RuleContext {
    pub os: OsName,
    pub arch: Arch,
    pub os_version: String,
    pub features: HashMap<String, bool>,
}

impl RuleContext {
    pub fn new(os: OsName, arch: Arch, os_version: impl Into<String>) -> Self {
        Self {
            os,
            arch,
            os_version: os_version.into(),
            features: HashMap::new(),
        }
    }

    /// Context for the machine this process runs on.
    pub fn current() -> Self {
        Self::new(current_os(), current_arch(), current_os_version())
    }

    pub fn with_feature(mut self, name: &str, enabled: bool) -> Self {
        self.features.insert(name.to_string(), enabled);
        self
    }

    pub fn with_features(mut self, features: &[(&str, bool)]) -> Self {
        for (k, v) in features {
            self.features.insert((*k).to_string(), *v);
        }
        self
    }

    pub fn feature(&self, name: &str) -> bool {
        *self.features.get(name).unwrap_or(&false)
    }
}

pub fn current_os() -> OsName {
    match std::env::consts::OS {
        "windows" => OsName::Windows,
        "macos" => OsName::MacOs,
        _ => OsName::Linux,
    }
}

pub fn current_arch() -> Arch {
    match std::env::consts::ARCH {
        "aarch64" => Arch::Arm64,
        "x86" => Arch::X86,
        _ => Arch::X86_64,
    }
}

/// Best-effort OS version detection, cached for the process lifetime.
pub fn current_os_version() -> &'static str {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(detect_os_version)
}

fn detect_os_version() -> String {
    match current_os() {
        OsName::Windows => {
            let out = std::process::Command::new("cmd")
                .args(["/C", "ver"])
                .output();
            if let Ok(out) = out {
                let text = String::from_utf8_lossy(&out.stdout);
                let re = regex::Regex::new(r"(\d+)\.(\d+)\.(\d+)(?:\.(\d+))?").unwrap();
                if let Some(c) = re.captures(&text) {
                    return c.get(0).map(|m| m.as_str().to_string()).unwrap_or_default();
                }
            }
            "10.0.0.0".into()
        }
        OsName::MacOs => std::process::Command::new("sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "14.0".into()),
        OsName::Linux => {
            let raw = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
            let re = regex::Regex::new(r"^\d+(\.\d+)*").unwrap();
            re.find(raw.trim())
                .map(|m| m.as_str().to_string())
                .unwrap_or_else(|| "6.0".into())
        }
    }
}

/// Compare dotted numeric versions: "10.0.17134" vs "10.0.9".
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let pa: Vec<u64> = a
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or(0))
        .collect();
    let pb: Vec<u64> = b
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap_or(0))
        .collect();
    for i in 0..pa.len().max(pb.len()) {
        let x = pa.get(i).copied().unwrap_or(0);
        let y = pb.get(i).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

fn os_rule_matches(os: &OsRule, ctx: &RuleContext) -> bool {
    if let Some(name) = &os.name {
        match OsName::from_rule_name(name) {
            Some(want) if want == ctx.os => {}
            _ => return false,
        }
    }
    if let Some(arch) = &os.arch {
        if !ctx.arch.rule_matches(arch) {
            return false;
        }
    }
    if let Some(version) = &os.version {
        match regex::Regex::new(version) {
            Ok(re) => {
                if !re.is_match(&ctx.os_version) {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    if let Some(range) = &os.version_range {
        if let Some(min) = &range.min {
            if compare_versions(&ctx.os_version, min) == std::cmp::Ordering::Less {
                return false;
            }
        }
        if let Some(max) = &range.max {
            if compare_versions(&ctx.os_version, max) != std::cmp::Ordering::Less {
                return false;
            }
        }
    }
    true
}

fn features_match(features: &HashMap<String, bool>, ctx: &RuleContext) -> bool {
    features.iter().all(|(k, want)| ctx.feature(k) == *want)
}

/// Evaluate a rule list against a context.
pub fn evaluate_rules(rules: &[Rule], ctx: &RuleContext) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        let os_ok = rule
            .os
            .as_ref()
            .map(|o| os_rule_matches(o, ctx))
            .unwrap_or(true);
        let features_ok = rule
            .features
            .as_ref()
            .map(|f| features_match(f, ctx))
            .unwrap_or(true);
        if os_ok && features_ok {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(action: &str, os: Option<(&str, Option<&str>, Option<&str>)>) -> Rule {
        Rule {
            action: action.into(),
            os: os.map(|(name, version, arch)| OsRule {
                name: Some(name.into()),
                version: version.map(str::to_string),
                arch: arch.map(str::to_string),
                version_range: None,
            }),
            features: None,
        }
    }

    #[test]
    fn empty_rules_allow() {
        let ctx = RuleContext::new(OsName::Linux, Arch::X86_64, "6.0");
        assert!(evaluate_rules(&[], &ctx));
    }

    #[test]
    fn allow_only_windows() {
        let rules = vec![rule("allow", Some(("windows", None, None)))];
        let linux = RuleContext::new(OsName::Linux, Arch::X86_64, "6.0");
        let windows = RuleContext::new(OsName::Windows, Arch::X86_64, "10.0");
        assert!(!evaluate_rules(&rules, &linux));
        assert!(evaluate_rules(&rules, &windows));
    }

    #[test]
    fn disallow_osx_after_allow_all() {
        let rules = vec![
            rule("allow", None),
            rule("disallow", Some(("osx", None, None))),
        ];
        let mac = RuleContext::new(OsName::MacOs, Arch::Arm64, "14.0");
        let win = RuleContext::new(OsName::Windows, Arch::X86_64, "10.0");
        assert!(!evaluate_rules(&rules, &mac));
        assert!(evaluate_rules(&rules, &win));
    }

    #[test]
    fn arch_rules() {
        let rules = vec![rule("allow", Some(("windows", None, Some("x86"))))];
        let x64 = RuleContext::new(OsName::Windows, Arch::X86_64, "10.0");
        let x86 = RuleContext::new(OsName::Windows, Arch::X86, "10.0");
        assert!(!evaluate_rules(&rules, &x64));
        assert!(evaluate_rules(&rules, &x86));
    }

    #[test]
    fn os_version_regex() {
        let rules = vec![rule("allow", Some(("osx", Some("^10\\."), None)))];
        let old = RuleContext::new(OsName::MacOs, Arch::X86_64, "10.15.7");
        let new = RuleContext::new(OsName::MacOs, Arch::X86_64, "14.2");
        assert!(evaluate_rules(&rules, &old));
        assert!(!evaluate_rules(&rules, &new));
    }

    #[test]
    fn version_range_rules() {
        let rules = vec![Rule {
            action: "allow".into(),
            os: Some(OsRule {
                name: Some("windows".into()),
                version_range: Some(VersionRange {
                    min: Some("10.0.17134".into()),
                    max: None,
                }),
                ..Default::default()
            }),
            features: None,
        }];
        let new = RuleContext::new(OsName::Windows, Arch::X86_64, "10.0.26100.2314");
        let old = RuleContext::new(OsName::Windows, Arch::X86_64, "10.0.17133");
        assert!(evaluate_rules(&rules, &new));
        assert!(!evaluate_rules(&rules, &old));
    }

    #[test]
    fn feature_rules() {
        let rules = vec![Rule {
            action: "allow".into(),
            os: None,
            features: Some(HashMap::from([("is_demo_user".to_string(), true)])),
        }];
        let off = RuleContext::new(OsName::Linux, Arch::X86_64, "6.0");
        let on = off.clone().with_feature("is_demo_user", true);
        assert!(!evaluate_rules(&rules, &off));
        assert!(evaluate_rules(&rules, &on));
    }

    #[test]
    fn compare_versions_numeric() {
        use std::cmp::Ordering::*;
        assert_eq!(compare_versions("10.0.17134", "10.0.9"), Greater);
        assert_eq!(compare_versions("10.0.17134", "10.0.17134"), Equal);
        assert_eq!(compare_versions("10.0.17133", "10.0.17134"), Less);
        assert_eq!(compare_versions("6.8.0-45-generic", "6.8"), Greater);
    }

    #[test]
    fn platform_names() {
        assert_eq!(
            OsName::Windows.runtime_platform(Arch::X86_64),
            "windows-x64"
        );
        assert_eq!(OsName::MacOs.runtime_platform(Arch::Arm64), "mac-os-arm64");
        assert_eq!(OsName::Linux.runtime_platform(Arch::Arm64), "linux-arm64");
    }
}
