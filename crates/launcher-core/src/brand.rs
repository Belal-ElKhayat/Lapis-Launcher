//! Product identity constants.
//!
//! The display name lives in exactly one Rust constant (`APP_DISPLAY_NAME`)
//! plus `src-tauri/tauri.conf.json`. Everything else (config dirs, user
//! agents, launcher brand argument) should derive from these values.

use std::sync::OnceLock;

/// Human readable product name.
pub const APP_DISPLAY_NAME: &str = "Lapis Launcher";

/// Crate / binary slug.
pub const APP_SLUG: &str = "lapis-launcher";

/// Directory name used for portable data and project directories.
pub const APP_DIR_NAME: &str = "LapisLauncher";

/// Version of the launcher, taken from Cargo at compile time.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Required disclaimer shown in the UI and README.
pub const DISCLAIMER: &str =
    "Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.";

/// Process-wide user agent for HTTP requests. Can be overridden with
/// `LAPIS_USER_AGENT` (useful for Modrinth, which asks for contact info).
pub fn user_agent() -> &'static str {
    static UA: OnceLock<String> = OnceLock::new();
    UA.get_or_init(|| {
        if let Ok(ua) = std::env::var("LAPIS_USER_AGENT") {
            if !ua.trim().is_empty() {
                return ua;
            }
        }
        format!("Belal-ElKhayat/{}/{}", APP_SLUG, APP_VERSION)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_is_descriptive() {
        let ua = user_agent();
        assert!(ua.contains(APP_SLUG));
        assert!(ua.contains(APP_VERSION));
    }
}
