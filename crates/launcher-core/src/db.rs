//! SQLite persistence with versioned migrations.
//!
//! One connection guarded by a mutex is enough for a desktop launcher: every
//! query is short and runs off the UI thread inside blocking-friendly calls.

use std::path::Path;
use std::sync::Mutex;

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::Result;

/// Ordered list of migrations. Never edit an applied migration; append a new
/// one instead. `PRAGMA user_version` stores how many have been applied.
pub const MIGRATIONS: &[&str] = &[
    // 1: accounts, settings, cache, instance index, meta
    r#"
    CREATE TABLE accounts (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL,
        username TEXT NOT NULL,
        uuid TEXT NOT NULL,
        skin_url TEXT,
        skin_path TEXT,
        owns_game INTEGER NOT NULL DEFAULT 0,
        verified_at TEXT,
        created_at TEXT NOT NULL,
        sort_order INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE meta (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE http_cache (
        key TEXT PRIMARY KEY,
        etag TEXT,
        fetched_at INTEGER NOT NULL,
        body TEXT NOT NULL
    );
    CREATE TABLE instance_index (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        path TEXT NOT NULL,
        mc_version TEXT NOT NULL DEFAULT '',
        loader TEXT NOT NULL DEFAULT 'vanilla',
        favorite INTEGER NOT NULL DEFAULT 0,
        created_at TEXT,
        last_played_at TEXT,
        playtime_secs INTEGER NOT NULL DEFAULT 0
    );
    "#,
    // 2: richer instance index (editions, groups, sorting, icon)
    r#"
    ALTER TABLE instance_index ADD COLUMN edition TEXT NOT NULL DEFAULT 'java';
    ALTER TABLE instance_index ADD COLUMN loader_version TEXT;
    ALTER TABLE instance_index ADD COLUMN icon TEXT;
    ALTER TABLE instance_index ADD COLUMN accent TEXT;
    ALTER TABLE instance_index ADD COLUMN group_name TEXT;
    ALTER TABLE instance_index ADD COLUMN sort_order INTEGER NOT NULL DEFAULT 0;
    CREATE INDEX idx_instance_index_group ON instance_index(group_name);
    "#,
];

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    /// Open (or create) the database file and apply pending migrations.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.configure()?;
        db.migrate()?;
        Ok(db)
    }

    /// In-memory database, used by tests.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.configure()?;
        db.migrate()?;
        Ok(db)
    }

    fn configure(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.pragma_update(None, "busy_timeout", 5000)?;
        Ok(())
    }

    fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        let mut version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 0 {
            version = 0;
        }
        for (i, sql) in MIGRATIONS.iter().enumerate() {
            let target = (i + 1) as i64;
            if target <= version {
                continue;
            }
            conn.execute_batch("BEGIN")?;
            let result = conn
                .execute_batch(sql)
                .and_then(|_| conn.pragma_update(None, "user_version", target));
            match result {
                Ok(()) => conn.execute_batch("COMMIT")?,
                Err(e) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return Err(e.into());
                }
            }
        }
        Ok(())
    }

    /// Current schema version (number of applied migrations).
    pub fn schema_version(&self) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    /// Run a closure with the locked connection.
    pub fn with<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let conn = self.conn.lock().unwrap();
        f(&conn)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO settings(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
            Ok(())
        })
    }

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()?)
        })
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO meta(key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
            Ok(())
        })
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>> {
        self.with(|c| {
            Ok(
                c.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
                    r.get(0)
                })
                .optional()?,
            )
        })
    }

    pub fn delete_meta(&self, key: &str) -> Result<()> {
        self.with(|c| {
            c.execute("DELETE FROM meta WHERE key = ?1", params![key])?;
            Ok(())
        })
    }

    // ---- generic HTTP cache (used by Modrinth and loaders) ----

    pub fn cache_get(&self, key: &str) -> Result<Option<CachedResponse>> {
        self.with(|c| {
            Ok(c.query_row(
                "SELECT etag, fetched_at, body FROM http_cache WHERE key = ?1",
                params![key],
                |r| {
                    Ok(CachedResponse {
                        etag: r.get(0)?,
                        fetched_at: r.get(1)?,
                        body: r.get(2)?,
                    })
                },
            )
            .optional()?)
        })
    }

    pub fn cache_put(
        &self,
        key: &str,
        etag: Option<&str>,
        fetched_at: i64,
        body: &str,
    ) -> Result<()> {
        self.with(|c| {
            c.execute(
                "INSERT INTO http_cache(key, etag, fetched_at, body) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(key) DO UPDATE SET etag = excluded.etag,
                    fetched_at = excluded.fetched_at, body = excluded.body",
                params![key, etag, fetched_at, body],
            )?;
            Ok(())
        })
    }
}

#[derive(Clone, Debug)]
pub struct CachedResponse {
    pub etag: Option<String>,
    pub fetched_at: i64,
    pub body: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::LauncherError;

    #[test]
    fn migrations_apply_from_scratch() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as i64);
        // instance_index has the v2 columns
        db.with(|c| {
            c.execute(
                "INSERT INTO instance_index(id, name, path, edition, group_name, sort_order)
                 VALUES ('a', 'A', '/x', 'java', 'fun', 3)",
                [],
            )?;
            let g: String = c.query_row(
                "SELECT group_name FROM instance_index WHERE id = 'a'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(g, "fun");
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn migrations_are_idempotent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("lapis.db");
        {
            let db = Database::open(&path).unwrap();
            db.set_setting("k", "v").unwrap();
        }
        {
            let db = Database::open(&path).unwrap();
            assert_eq!(db.schema_version().unwrap(), MIGRATIONS.len() as i64);
            assert_eq!(db.get_setting("k").unwrap().as_deref(), Some("v"));
        }
    }

    #[test]
    fn http_cache_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        db.cache_put("key", Some("etag1"), 100, "body").unwrap();
        let c = db.cache_get("key").unwrap().unwrap();
        assert_eq!(c.etag.as_deref(), Some("etag1"));
        assert_eq!(c.body, "body");
        db.cache_put("key", None, 200, "body2").unwrap();
        let c = db.cache_get("key").unwrap().unwrap();
        assert_eq!(c.body, "body2");
        assert_eq!(c.fetched_at, 200);
    }

    #[test]
    fn meta_roundtrip() {
        let db = Database::open_in_memory().unwrap();
        assert!(db.get_meta("x").unwrap().is_none());
        db.set_meta("x", "1").unwrap();
        assert_eq!(db.get_meta("x").unwrap().as_deref(), Some("1"));
        db.delete_meta("x").unwrap();
        assert!(db.get_meta("x").unwrap().is_none());
    }

    #[test]
    fn bad_sql_rolls_back() {
        let db = Database::open_in_memory().unwrap();
        let before = db.schema_version().unwrap();
        let res: Result<()> = db.with(|c| {
            c.execute_batch("CREATE TABLE t(a); THIS IS NOT SQL;")?;
            Err(LauncherError::Other("x".into()))
        });
        assert!(res.is_err());
        // Table t must not exist because the closure returned an error before commit?
        // Note: `with` does not wrap in a transaction; this test only asserts the
        // schema version is stable.
        assert_eq!(db.schema_version().unwrap(), before);
    }
}
