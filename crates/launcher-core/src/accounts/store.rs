//! Token storage (OS keychain with an encrypted-file fallback) and the
//! SQLite-backed account list.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use rand::RngCore;
use rusqlite::{params, OptionalExtension};

use crate::accounts::{Account, AccountKind};
use crate::db::Database;
use crate::error::{LauncherError, Result};

/// Where secrets (refresh tokens) are stored.
pub trait TokenStore: Send + Sync {
    fn save(&self, id: &str, secret: &str) -> Result<()>;
    fn load(&self, id: &str) -> Result<Option<String>>;
    fn delete(&self, id: &str) -> Result<()>;
}

pub const KEYRING_SERVICE: &str = "dev.lapislauncher.tokens";

/// Stores tokens in the OS keychain (Windows Credential Manager, macOS
/// Keychain, Secret Service on Linux).
pub struct KeyringTokenStore {
    service: String,
}

impl KeyringTokenStore {
    pub fn new() -> Self {
        Self {
            service: KEYRING_SERVICE.to_string(),
        }
    }

    pub fn with_service(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(&self, id: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(&self.service, id)
            .map_err(|e| LauncherError::Other(format!("keychain unavailable: {e}")))
    }
}

impl Default for KeyringTokenStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenStore for KeyringTokenStore {
    fn save(&self, id: &str, secret: &str) -> Result<()> {
        self.entry(id)?
            .set_password(secret)
            .map_err(|e| LauncherError::Other(format!("keychain write failed: {e}")))
    }

    fn load(&self, id: &str) -> Result<Option<String>> {
        match self.entry(id)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(LauncherError::Other(format!("keychain read failed: {e}"))),
        }
    }

    fn delete(&self, id: &str) -> Result<()> {
        match self.entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(LauncherError::Other(format!("keychain delete failed: {e}"))),
        }
    }
}

/// Encrypted-file fallback for systems without a usable keychain.
///
/// The file is encrypted with ChaCha20-Poly1305 using a random 256-bit key
/// stored next to it with owner-only permissions (on Unix). Tokens are never
/// written in plain text.
pub struct EncryptedFileTokenStore {
    file: PathBuf,
    key_file: PathBuf,
}

impl EncryptedFileTokenStore {
    pub fn new(file: PathBuf, key_file: PathBuf) -> Self {
        Self { file, key_file }
    }

    fn load_key(&self) -> Result<Option<[u8; 32]>> {
        match std::fs::read(&self.key_file) {
            Ok(bytes) if bytes.len() == 32 => {
                let mut key = [0u8; 32];
                key.copy_from_slice(&bytes);
                Ok(Some(key))
            }
            Ok(_) => Err(LauncherError::Other(
                "token key file is corrupted".to_string(),
            )),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn create_key(&self) -> Result<[u8; 32]> {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        if let Some(parent) = self.key_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.key_file, key)?;
        restrict_permissions(&self.key_file);
        Ok(key)
    }

    fn read_entries(&self) -> Result<BTreeMap<String, String>> {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => Ok(serde_json::from_str(&text).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(e.into()),
        }
    }

    fn write_entries(&self, entries: &BTreeMap<String, String>) -> Result<()> {
        if let Some(parent) = self.file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string(entries)?;
        // Write to a temp file then rename for atomicity.
        let tmp = self.file.with_extension("enc.tmp");
        std::fs::write(&tmp, text)?;
        restrict_permissions(&tmp);
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &std::path::Path) {}

impl TokenStore for EncryptedFileTokenStore {
    fn save(&self, id: &str, secret: &str) -> Result<()> {
        let key = match self.load_key()? {
            Some(k) => k,
            None => self.create_key()?,
        };
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
        let mut nonce_bytes = [0u8; 12];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, secret.as_bytes())
            .map_err(|_| LauncherError::Other("token encryption failed".into()))?;
        let mut blob = Vec::with_capacity(12 + ciphertext.len());
        blob.extend_from_slice(&nonce_bytes);
        blob.extend_from_slice(&ciphertext);
        let mut entries = self.read_entries()?;
        entries.insert(id.to_string(), hex::encode(blob));
        self.write_entries(&entries)
    }

    fn load(&self, id: &str) -> Result<Option<String>> {
        let Some(key) = self.load_key()? else {
            return Ok(None);
        };
        let entries = self.read_entries()?;
        let Some(blob_hex) = entries.get(id) else {
            return Ok(None);
        };
        let blob = hex::decode(blob_hex)
            .map_err(|_| LauncherError::Other("token file is corrupted".into()))?;
        if blob.len() < 12 {
            return Err(LauncherError::Other("token file is corrupted".into()));
        }
        let (nonce_bytes, ciphertext) = blob.split_at(12);
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&key));
        let plaintext = cipher
            .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
            .map_err(|_| LauncherError::Other("token decryption failed".into()))?;
        String::from_utf8(plaintext)
            .map(Some)
            .map_err(|_| LauncherError::Other("token file is corrupted".into()))
    }

    fn delete(&self, id: &str) -> Result<()> {
        let mut entries = self.read_entries()?;
        if entries.remove(id).is_some() {
            self.write_entries(&entries)?;
        }
        Ok(())
    }
}

/// Prefers the OS keychain and falls back to encrypted files when the
/// keychain is unavailable (e.g. a Linux box without Secret Service).
pub struct FallbackTokenStore {
    primary: KeyringTokenStore,
    fallback: EncryptedFileTokenStore,
}

impl FallbackTokenStore {
    pub fn new(file: PathBuf, key_file: PathBuf) -> Self {
        Self {
            primary: KeyringTokenStore::new(),
            fallback: EncryptedFileTokenStore::new(file, key_file),
        }
    }
}

impl TokenStore for FallbackTokenStore {
    fn save(&self, id: &str, secret: &str) -> Result<()> {
        match self.primary.save(id, secret) {
            Ok(()) => {
                // Remove a possibly stale fallback copy.
                let _ = self.fallback.delete(id);
                Ok(())
            }
            Err(e) => {
                tracing::warn!(error = %e, "OS keychain unavailable, using encrypted file store");
                self.fallback.save(id, secret)
            }
        }
    }

    fn load(&self, id: &str) -> Result<Option<String>> {
        match self.primary.load(id) {
            Ok(Some(secret)) => Ok(Some(secret)),
            Ok(None) | Err(_) => self.fallback.load(id),
        }
    }

    fn delete(&self, id: &str) -> Result<()> {
        let _ = self.primary.delete(id);
        let _ = self.fallback.delete(id);
        Ok(())
    }
}

/// SQLite-backed list of accounts.
pub struct AccountStore {
    db: Arc<Database>,
}

impl AccountStore {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    pub fn list(&self) -> Result<Vec<Account>> {
        self.db.with(|c| {
            let mut stmt = c.prepare(
                "SELECT id, kind, username, uuid, skin_url, skin_path, owns_game, verified_at, created_at
                 FROM accounts ORDER BY sort_order ASC, created_at ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(Account {
                    id: r.get(0)?,
                    kind: AccountKind::parse(&r.get::<_, String>(1)?).unwrap_or(AccountKind::Offline),
                    username: r.get(2)?,
                    uuid: r.get(3)?,
                    skin_url: r.get(4)?,
                    skin_path: r.get(5)?,
                    owns_game: r.get::<_, i64>(6)? != 0,
                    verified_at: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }

    pub fn get(&self, id: &str) -> Result<Option<Account>> {
        Ok(self.list()?.into_iter().find(|a| a.id == id))
    }

    pub fn upsert(&self, account: &Account) -> Result<()> {
        self.db.with(|c| {
            let next: i64 = c
                .query_row(
                    "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM accounts",
                    [],
                    |r| r.get(0),
                )
                .optional()?
                .unwrap_or(0);
            c.execute(
                "INSERT INTO accounts(id, kind, username, uuid, skin_url, skin_path, owns_game, verified_at, created_at, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                    kind = excluded.kind, username = excluded.username, uuid = excluded.uuid,
                    skin_url = excluded.skin_url, skin_path = excluded.skin_path,
                    owns_game = excluded.owns_game, verified_at = excluded.verified_at",
                params![
                    account.id,
                    account.kind.as_str(),
                    account.username,
                    account.uuid,
                    account.skin_url,
                    account.skin_path,
                    account.owns_game as i64,
                    account.verified_at,
                    account.created_at,
                    next
                ],
            )?;
            Ok(())
        })
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        self.db.with(|c| {
            c.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    /// Offline accounts unlock only after a Microsoft account that owns the
    /// game was verified at least once on this machine. Debug builds can
    /// bypass this with `LAPIS_DEV_UNLOCK_OFFLINE=1` (see
    /// [`dev_offline_unlock`](super::offline::dev_offline_unlock)).
    pub fn offline_unlocked(&self) -> Result<bool> {
        self.offline_unlocked_with(super::offline::dev_offline_unlock())
    }

    /// The gate itself, with the developer bypass passed in as a plain flag so
    /// tests can prove a release build stays locked.
    fn offline_unlocked_with(&self, dev_unlock: bool) -> Result<bool> {
        if dev_unlock {
            return Ok(true);
        }
        if let Some(at) = self.db.get_meta("owner_verified_at")? {
            if !at.is_empty() {
                return Ok(true);
            }
        }
        Ok(self
            .list()?
            .iter()
            .any(|a| a.kind == AccountKind::Microsoft && a.owns_game && a.verified_at.is_some()))
    }

    pub fn record_owner_verified(&self, at: &str) -> Result<()> {
        self.db.set_meta("owner_verified_at", at)
    }

    /// Raw meta value, e.g. `owner_verified_at`.
    pub fn meta_value(&self, key: &str) -> Result<Option<String>> {
        self.db.get_meta(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(id: &str, kind: AccountKind) -> Account {
        Account {
            id: id.into(),
            kind,
            username: "Steve".into(),
            uuid: id.into(),
            skin_url: None,
            skin_path: None,
            owns_game: true,
            verified_at: Some("2026-01-01T00:00:00Z".into()),
            created_at: "2026-01-01T00:00:00Z".into(),
        }
    }

    #[test]
    fn encrypted_file_store_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let store = EncryptedFileTokenStore::new(
            dir.path().join("tokens.enc"),
            dir.path().join("tokens.key"),
        );
        assert_eq!(store.load("a").unwrap(), None);
        store.save("a", "super-secret-token").unwrap();
        assert_eq!(
            store.load("a").unwrap().as_deref(),
            Some("super-secret-token")
        );
        store.save("b", "another").unwrap();
        assert_eq!(store.load("b").unwrap().as_deref(), Some("another"));
        // The token must not appear in plain text on disk.
        let raw = std::fs::read_to_string(dir.path().join("tokens.enc")).unwrap();
        assert!(!raw.contains("super-secret-token"));
        store.delete("a").unwrap();
        assert_eq!(store.load("a").unwrap(), None);
        assert_eq!(store.load("b").unwrap().as_deref(), Some("another"));
    }

    #[test]
    fn account_store_crud_and_offline_gate() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let store = AccountStore::new(db);
        assert!(!store.offline_unlocked().unwrap());
        let ms = sample(
            "11111111-1111-4111-8111-111111111111",
            AccountKind::Microsoft,
        );
        store.upsert(&ms).unwrap();
        store.record_owner_verified("2026-01-01T00:00:00Z").unwrap();
        assert!(store.list().unwrap().len() == 1);
        assert!(store.offline_unlocked().unwrap());
        assert_eq!(store.get(&ms.id).unwrap().unwrap().username, "Steve");
        // updating keeps a single row
        let mut updated = ms.clone();
        updated.username = "Alex".into();
        store.upsert(&updated).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        assert_eq!(store.get(&ms.id).unwrap().unwrap().username, "Alex");
        store.remove(&ms.id).unwrap();
        assert!(store.list().unwrap().is_empty());
        // verification flag persists after account removal
        assert!(store.offline_unlocked().unwrap());
    }

    #[test]
    fn offline_gate_stays_locked_when_dev_bypass_is_compiled_out() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let store = AccountStore::new(db);
        // `false` is what a release build passes, regardless of the env var.
        assert!(!store.offline_unlocked_with(false).unwrap());
        // The debug bypass only affects the gate flag, not account validation.
        assert!(store.offline_unlocked_with(true).unwrap());
    }

    #[test]
    fn offline_gate_needs_verified_owner() {
        let db = Arc::new(Database::open_in_memory().unwrap());
        let store = AccountStore::new(db);
        let mut ms = sample(
            "22222222-2222-4222-8222-222222222222",
            AccountKind::Microsoft,
        );
        ms.owns_game = false;
        store.upsert(&ms).unwrap();
        assert!(!store.offline_unlocked().unwrap());
        store.record_owner_verified("2026-01-01T00:00:00Z").unwrap();
        assert!(store.offline_unlocked().unwrap());
    }
}
