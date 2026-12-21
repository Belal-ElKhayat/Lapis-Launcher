//! Accounts: a single abstraction the launch code uses, with two kinds of
//! accounts behind it (Microsoft and offline).
//!
//! Launch code never cares which kind of account it has. It calls
//! `account_manager.launch_session(&account)` and gets a [`LaunchSession`].

pub mod microsoft;
pub mod offline;
pub mod store;

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::accounts::microsoft::{DevicePoll, MicrosoftProvider};
use crate::accounts::offline::{offline_uuid, validate_username, OfflineProvider};
use crate::accounts::store::{AccountStore, TokenStore};
use crate::db::Database;
use crate::error::{LauncherError, Result};
use crate::http::SharedHttp;
use crate::time::{now_rfc3339, now_unix, unix_to_rfc3339};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Microsoft,
    Offline,
}

impl AccountKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AccountKind::Microsoft => "microsoft",
            AccountKind::Offline => "offline",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "microsoft" | "msa" => Some(AccountKind::Microsoft),
            "offline" | "legacy" => Some(AccountKind::Offline),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    /// Stable id: the player's (dashed) UUID.
    pub id: String,
    pub kind: AccountKind,
    pub username: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    /// Local skin file for offline accounts (display only).
    pub skin_path: Option<String>,
    pub owns_game: bool,
    /// RFC 3339 timestamp of the last successful online verification.
    pub verified_at: Option<String>,
    pub created_at: String,
}

impl Account {
    pub fn is_offline(&self) -> bool {
        self.kind == AccountKind::Offline
    }
}

/// Everything the launch code needs to start a game session.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSession {
    pub account_id: String,
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub xuid: Option<String>,
    pub client_id: Option<String>,
}

impl LaunchSession {
    /// A short description that never includes the access token.
    pub fn redacted_summary(&self) -> String {
        format!(
            "user={} uuid={} type={} token=<redacted>",
            self.username, self.uuid, self.user_type
        )
    }
}

/// Contract every account kind implements.
#[async_trait]
pub trait AccountProvider: Send + Sync {
    fn kind(&self) -> AccountKind;
    /// Produce a launch session. Must refresh silently when possible.
    async fn launch_session(&self, account: &Account) -> Result<LaunchSession>;
    /// Re-verify the account online (Microsoft) or re-derive the identity
    /// (offline). Returns the updated account.
    async fn refresh(&self, account: &Account) -> Result<Account>;
}

/// Public view of a device-code request (the device code itself stays in Rust).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeInfo {
    /// Short-lived device code used for polling. Not a credential.
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum DeviceLoginStatus {
    Pending,
    SlowDown,
    Complete { account: Account },
}

/// Coordinates account storage, the Microsoft flow and offline accounts.
pub struct AccountManager {
    pub store: AccountStore,
    pub tokens: Arc<dyn TokenStore>,
    pub http: SharedHttp,
    microsoft: Option<MicrosoftProvider>,
    offline: OfflineProvider,
}

impl AccountManager {
    pub fn new(
        db: Arc<Database>,
        tokens: Arc<dyn TokenStore>,
        http: SharedHttp,
        client_id: Option<String>,
    ) -> Self {
        let microsoft = client_id
            .filter(|id| !id.trim().is_empty())
            .map(|id| MicrosoftProvider::new(http.clone(), id, tokens.clone()));
        Self {
            store: AccountStore::new(db),
            tokens,
            http,
            microsoft,
            offline: OfflineProvider,
        }
    }

    pub fn microsoft_configured(&self) -> bool {
        self.microsoft.is_some()
    }

    pub fn microsoft(&self) -> Result<&MicrosoftProvider> {
        self.microsoft.as_ref().ok_or_else(|| {
            LauncherError::Auth(
                "Microsoft sign-in is not configured. Set the LAPIS_MS_CLIENT_ID environment variable (or ms_client_id in config.local.toml) and restart the launcher.".into(),
            )
        })
    }

    pub fn list(&self) -> Result<Vec<Account>> {
        self.store.list()
    }

    pub fn offline_unlocked(&self) -> Result<bool> {
        self.store.offline_unlocked()
    }

    // ---- Microsoft flow ----

    pub async fn start_device_login(&self) -> Result<DeviceCodeInfo> {
        let ms = self.microsoft()?;
        let resp = ms.request_device_code().await?;
        Ok(DeviceCodeInfo {
            device_code: resp.device_code,
            user_code: resp.user_code,
            verification_uri: resp.verification_uri,
            expires_in: resp.expires_in,
            interval: resp.interval.max(1),
            message: resp.message,
        })
    }

    /// Poll once. On completion the account is saved and returned.
    pub async fn poll_device_login(&self, device_code: &str) -> Result<DeviceLoginStatus> {
        let ms = self.microsoft()?;
        match ms.poll_device_code(device_code).await? {
            DevicePoll::Pending => Ok(DeviceLoginStatus::Pending),
            DevicePoll::SlowDown => Ok(DeviceLoginStatus::SlowDown),
            DevicePoll::Complete(tokens) => {
                let (mut account, _tokens) = ms.complete_login(tokens).await?;
                // Keep the original creation date when the account already exists.
                if let Some(existing) = self.store.get(&account.id)? {
                    account.created_at = existing.created_at;
                }
                account.verified_at = Some(now_rfc3339());
                self.store.upsert(&account)?;
                if account.owns_game {
                    self.store.record_owner_verified(&now_rfc3339())?;
                }
                Ok(DeviceLoginStatus::Complete { account })
            }
        }
    }

    // ---- offline flow ----

    pub async fn add_offline_account(&self, username: &str) -> Result<Account> {
        if !self.store.offline_unlocked()? {
            return Err(LauncherError::Account(
                "Offline accounts unlock after a Microsoft account that owns Minecraft has signed in on this computer.".into(),
            ));
        }
        let username = username.trim();
        validate_username(username)?;
        let uuid = offline_uuid(username);
        if self.store.get(&uuid)?.is_some() {
            return Err(LauncherError::Account(format!(
                "An offline account named \"{username}\" already exists."
            )));
        }
        let account = Account {
            id: uuid.clone(),
            kind: AccountKind::Offline,
            username: username.to_string(),
            uuid,
            skin_url: None,
            skin_path: None,
            owns_game: false,
            verified_at: None,
            created_at: now_rfc3339(),
        };
        self.store.upsert(&account)?;
        Ok(account)
    }

    /// Rename an offline account. The identity (UUID) changes with the name;
    /// the launcher explains this in its warning dialog.
    pub async fn rename_offline_account(&self, id: &str, new_username: &str) -> Result<Account> {
        let existing = self
            .store
            .get(id)?
            .ok_or_else(|| LauncherError::NotFound("account".into()))?;
        if existing.kind != AccountKind::Offline {
            return Err(LauncherError::InvalidInput(
                "Only offline accounts can be renamed.".into(),
            ));
        }
        let new_username = new_username.trim();
        validate_username(new_username)?;
        if new_username == existing.username {
            return Ok(existing);
        }
        let new_uuid = offline_uuid(new_username);
        if self.store.get(&new_uuid)?.is_some() {
            return Err(LauncherError::Account(format!(
                "An offline account named \"{new_username}\" already exists."
            )));
        }
        let updated = Account {
            id: new_uuid.clone(),
            username: new_username.to_string(),
            uuid: new_uuid,
            ..existing
        };
        self.store.upsert(&updated)?;
        self.store.remove(id)?;
        Ok(updated)
    }

    /// Set or clear the local (display-only) skin for an offline account.
    pub fn set_offline_skin(&self, id: &str, skin_path: Option<&str>) -> Result<Account> {
        let existing = self
            .store
            .get(id)?
            .ok_or_else(|| LauncherError::NotFound("account".into()))?;
        if existing.kind != AccountKind::Offline {
            return Err(LauncherError::InvalidInput(
                "Local skins are only used for offline accounts.".into(),
            ));
        }
        let updated = Account {
            skin_path: skin_path.map(str::to_string),
            ..existing
        };
        self.store.upsert(&updated)?;
        Ok(updated)
    }

    // ---- generic ----

    pub fn provider_for(&self, account: &Account) -> Result<&dyn AccountProvider> {
        match account.kind {
            AccountKind::Microsoft => Ok(self.microsoft()? as &dyn AccountProvider),
            AccountKind::Offline => Ok(&self.offline as &dyn AccountProvider),
        }
    }

    /// Get a launch session for any kind of account.
    pub async fn launch_session(&self, account: &Account) -> Result<LaunchSession> {
        let provider = self.provider_for(account)?;
        provider.launch_session(account).await
    }

    /// Re-verify the account, update stored data and the verification flag.
    pub async fn refresh(&self, account: &Account) -> Result<Account> {
        let provider = self.provider_for(account)?;
        let mut updated = provider.refresh(account).await?;
        if let Some(existing) = self.store.get(&account.id)? {
            updated.created_at = existing.created_at;
            if updated.skin_path.is_none() {
                updated.skin_path = existing.skin_path;
            }
        }
        if updated.kind == AccountKind::Microsoft {
            updated.verified_at = Some(now_rfc3339());
        }
        self.store.upsert(&updated)?;
        if updated.kind == AccountKind::Microsoft && updated.owns_game {
            self.store.record_owner_verified(&now_rfc3339())?;
        }
        Ok(updated)
    }

    pub async fn remove(&self, account_id: &str) -> Result<()> {
        self.store.remove(account_id)?;
        let _ = self.tokens.delete(account_id);
        Ok(())
    }

    /// RFC 3339 date of the last successful online verification, if any.
    pub fn owner_verified_at(&self) -> Result<Option<String>> {
        Ok(self
            .store
            .meta_value("owner_verified_at")?
            .map(|ts| ts.parse::<i64>().map(unix_to_rfc3339).unwrap_or(ts)))
    }

    /// Seconds since the epoch, used by tests.
    pub fn now() -> i64 {
        now_unix()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_kind_roundtrip() {
        assert_eq!(
            AccountKind::parse("microsoft"),
            Some(AccountKind::Microsoft)
        );
        assert_eq!(AccountKind::parse("offline"), Some(AccountKind::Offline));
        assert_eq!(AccountKind::parse("github"), None);
        assert_eq!(AccountKind::Microsoft.as_str(), "microsoft");
    }

    #[test]
    fn session_summary_redacts_token() {
        let s = LaunchSession {
            account_id: "id".into(),
            username: "Steve".into(),
            uuid: "uuid".into(),
            access_token: "eyJhbGciOiJSUzI1NiJ9.secret".into(),
            user_type: "msa".into(),
            xuid: None,
            client_id: None,
        };
        let summary = s.redacted_summary();
        assert!(summary.contains("Steve"));
        assert!(!summary.contains("secret"));
        assert!(summary.contains("<redacted>"));
    }

    #[test]
    fn account_serde_uses_camel_case() {
        let a = Account {
            id: "id".into(),
            kind: AccountKind::Offline,
            username: "Steve".into(),
            uuid: "uuid".into(),
            skin_url: None,
            skin_path: None,
            owns_game: false,
            verified_at: None,
            created_at: "2026-01-01T00:00:00Z".into(),
        };
        let json = serde_json::to_string(&a).unwrap();
        assert!(json.contains("\"ownsGame\":false"));
        assert!(json.contains("\"skinUrl\":null"));
        let back: Account = serde_json::from_str(&json).unwrap();
        assert_eq!(a, back);
    }
}
