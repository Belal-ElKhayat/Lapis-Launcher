//! Offline accounts.
//!
//! Offline mode is a normal feature for LAN play, development, travel and
//! servers with `online-mode=false`. The launcher gates it behind a verified
//! Microsoft account that owns the game (see `AccountStore::offline_unlocked`)
//! and shows clear warnings about its limits.

use async_trait::async_trait;
use md5::{Digest, Md5};

use crate::accounts::{Account, AccountKind, AccountProvider, LaunchSession};
use crate::error::{LauncherError, Result};

/// Persistently shown warnings for offline accounts.
pub const OFFLINE_WARNINGS: &[&str] = &[
    "Offline accounts can't join online-mode servers.",
    "Changing your username creates a new player identity. Your old world data and inventory will not follow.",
    "No skins or capes from Mojang, and no Realms or other online services.",
    "Please support the developers by buying the game.",
];

/// Developer-only bypass of the offline-account gate.
///
/// This exists only in debug builds and is active only when
/// `LAPIS_DEV_UNLOCK_OFFLINE=1`. Release builds never read the variable.
#[cfg(debug_assertions)]
pub fn dev_offline_unlock() -> bool {
    dev_offline_unlock_from(
        true,
        std::env::var("LAPIS_DEV_UNLOCK_OFFLINE").ok().as_deref(),
    )
}

/// Release builds ignore the environment variable completely.
#[cfg(not(debug_assertions))]
pub fn dev_offline_unlock() -> bool {
    false
}

/// Pure form of the bypass decision. Tests use it to assert the release
/// behaviour without mutating the process environment.
#[cfg(any(debug_assertions, test))]
fn dev_offline_unlock_from(debug: bool, value: Option<&str>) -> bool {
    debug && value == Some("1")
}

/// Offline usernames: 3–16 characters, letters, digits and underscore.
pub fn validate_username(name: &str) -> Result<()> {
    let len = name.chars().count();
    if !(3..=16).contains(&len) {
        return Err(LauncherError::InvalidInput(
            "Usernames must be 3 to 16 characters long.".into(),
        ));
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(LauncherError::InvalidInput(
            "Usernames can only contain letters, numbers and underscores.".into(),
        ));
    }
    Ok(())
}

/// Derive the offline UUID the same way vanilla does: MD5 of
/// `"OfflinePlayer:" + name`, marked as a version-3 UUID.
pub fn offline_uuid(name: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(b"OfflinePlayer:");
    hasher.update(name.as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30; // version 3
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // RFC 4122 variant
    let h = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &h[0..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..32]
    )
}

/// The dummy access token used for offline sessions. Servers running in
/// offline mode do not validate it.
pub const OFFLINE_ACCESS_TOKEN: &str = "0";

/// Provider for offline accounts.
#[derive(Debug, Default, Clone, Copy)]
pub struct OfflineProvider;

#[async_trait]
impl AccountProvider for OfflineProvider {
    fn kind(&self) -> AccountKind {
        AccountKind::Offline
    }

    async fn launch_session(&self, account: &Account) -> Result<LaunchSession> {
        if account.kind != AccountKind::Offline {
            return Err(LauncherError::Account(
                "offline provider can only launch offline accounts".into(),
            ));
        }
        validate_username(&account.username)?;
        Ok(LaunchSession {
            account_id: account.id.clone(),
            username: account.username.clone(),
            // The stored uuid is the offline-derived one. Re-derive it so a
            // renamed account can never launch with a stale identity.
            uuid: offline_uuid(&account.username),
            access_token: OFFLINE_ACCESS_TOKEN.to_string(),
            // "legacy" works on every Minecraft version, including the
            // versions that predate the modern `msa` user type.
            user_type: "legacy".to_string(),
            xuid: None,
            client_id: None,
        })
    }

    async fn refresh(&self, account: &Account) -> Result<Account> {
        let mut refreshed = account.clone();
        refreshed.uuid = offline_uuid(&account.username);
        Ok(refreshed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_uuid_pairs() {
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
        assert_eq!(offline_uuid("jeb_"), "a762f560-4fce-3236-812a-b80efff0b62b");
        assert_eq!(
            offline_uuid("Steve"),
            "5627dd98-e6be-3c21-b8a8-e92344183641"
        );
        assert_eq!(offline_uuid("Alex"), "36532b5e-c442-3dbb-a24c-c7e55d0f979a");
        assert_eq!(
            offline_uuid("Player123"),
            "3da1e349-17b0-38ed-a07b-1e78c8ebd956"
        );
    }

    #[test]
    fn uuid_is_version_3_and_rfc4122_variant() {
        let uuid = offline_uuid("TestUser");
        let parsed = uuid::Uuid::parse_str(&uuid).unwrap();
        assert_eq!(parsed.get_version_num(), 3);
        assert_eq!(parsed.get_variant(), uuid::Variant::RFC4122);
        assert_eq!(offline_uuid("TestUser"), uuid);
        assert_ne!(offline_uuid("TestUser"), offline_uuid("testuser"));
    }

    #[test]
    fn username_validation() {
        assert!(validate_username("Steve").is_ok());
        assert!(validate_username("abc").is_ok());
        assert!(validate_username("A_very_long_name").is_ok()); // 16 chars
        assert!(validate_username("ab").is_err());
        assert!(validate_username("A_very_long_nameX").is_err()); // 17 chars
        assert!(validate_username("bad name").is_err());
        assert!(validate_username("bad-name").is_err());
        assert!(validate_username("naïve").is_err());
        assert!(validate_username("").is_err());
    }

    #[tokio::test]
    async fn launch_session_has_expected_fields() {
        let account = Account {
            id: offline_uuid("Steve"),
            kind: AccountKind::Offline,
            username: "Steve".into(),
            uuid: "stale".into(),
            skin_url: None,
            skin_path: None,
            owns_game: false,
            verified_at: None,
            created_at: "2026-01-01T00:00:00Z".into(),
        };
        let session = OfflineProvider.launch_session(&account).await.unwrap();
        assert_eq!(session.username, "Steve");
        assert_eq!(session.uuid, offline_uuid("Steve"));
        assert_eq!(session.user_type, "legacy");
        assert_eq!(session.access_token, "0");
        assert!(session.xuid.is_none());
    }

    #[test]
    fn dev_unlock_is_debug_only_and_reads_the_env_value() {
        assert!(dev_offline_unlock_from(true, Some("1")));
        // A release build must ignore the env var even when it is set.
        assert!(!dev_offline_unlock_from(false, Some("1")));
        assert!(!dev_offline_unlock_from(true, Some("0")));
        assert!(!dev_offline_unlock_from(true, None));
    }

    #[cfg(not(debug_assertions))]
    #[test]
    fn release_build_never_unlocks_offline_accounts() {
        assert!(!dev_offline_unlock());
    }

    #[test]
    fn warnings_are_complete() {
        assert_eq!(OFFLINE_WARNINGS.len(), 4);
        assert!(OFFLINE_WARNINGS[0].contains("online-mode"));
        assert!(OFFLINE_WARNINGS[3].contains("buying the game"));
    }
}
