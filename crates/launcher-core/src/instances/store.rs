//! Instance persistence: `instance.json` on disk is the source of truth; the
//! SQLite `instance_index` table mirrors it for fast queries and sorting.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::params;

use crate::db::Database;
use crate::error::{LauncherError, Result};
use crate::instances::model::{Instance, LoaderKind};
use crate::paths::AppPaths;
use crate::time::{now_rfc3339, now_unix};

pub const INSTANCE_FILE: &str = "instance.json";

pub struct InstanceStore {
    paths: AppPaths,
    db: Arc<Database>,
}

impl InstanceStore {
    pub fn new(paths: AppPaths, db: Arc<Database>) -> Self {
        Self { paths, db }
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn instance_dir(&self, id: &str) -> Result<PathBuf> {
        if !Instance::is_valid_id(id) {
            return Err(LauncherError::NotFound(format!("instance {id}")));
        }
        Ok(self.paths.instances_dir().join(id))
    }

    /// Scan the instances folder, sync the SQLite index and return all
    /// instances ordered by `sort_order`, then `created_at`.
    pub fn list(&self) -> Result<Vec<Instance>> {
        let mut out = Vec::new();
        let dir = self.paths.instances_dir();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path().join(INSTANCE_FILE);
                if !path.is_file() {
                    continue;
                }
                match std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| serde_json::from_str::<Instance>(&t).ok())
                {
                    Some(inst) if Instance::is_valid_id(&inst.id) => {
                        self.sync_index(&inst)?;
                        out.push(inst);
                    }
                    Some(_) => {
                        tracing::warn!(path = %path.display(), "ignoring instance with invalid id")
                    }
                    None => {
                        tracing::warn!(path = %path.display(), "ignoring unreadable instance.json")
                    }
                }
            }
        }
        out.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    pub fn get(&self, id: &str) -> Result<Instance> {
        let dir = self.instance_dir(id)?;
        let path = dir.join(INSTANCE_FILE);
        let text = std::fs::read_to_string(&path)
            .map_err(|_| LauncherError::NotFound(format!("instance {id}")))?;
        let inst: Instance = serde_json::from_str(&text)?;
        Ok(inst)
    }

    pub fn exists(&self, id: &str) -> bool {
        self.instance_dir(id)
            .map(|d| d.join(INSTANCE_FILE).is_file())
            .unwrap_or(false)
    }

    /// Create a new instance folder. Fails when the id already exists.
    pub fn create(&self, instance: Instance) -> Result<Instance> {
        if !Instance::is_valid_id(&instance.id) {
            return Err(LauncherError::InvalidInput("invalid instance id".into()));
        }
        let mut instance = instance.sanitize();
        let dir = self.instance_dir(&instance.id)?;
        if dir.join(INSTANCE_FILE).exists() {
            return Err(LauncherError::InvalidInput(format!(
                "an instance with id {} already exists",
                instance.id
            )));
        }
        if instance.created_at.is_empty() {
            instance.created_at = now_rfc3339();
        }
        std::fs::create_dir_all(dir.join("minecraft"))?;
        std::fs::create_dir_all(dir.join("minecraft").join("mods"))?;
        self.write(&instance)?;
        Ok(instance)
    }

    /// Persist changes to `instance.json` and the index.
    pub fn save(&self, instance: &Instance) -> Result<()> {
        let dir = self.instance_dir(&instance.id)?;
        if !dir.is_dir() {
            return Err(LauncherError::NotFound(format!("instance {}", instance.id)));
        }
        let instance = instance.clone().sanitize();
        self.write(&instance)?;
        Ok(())
    }

    fn write(&self, instance: &Instance) -> Result<()> {
        let dir = self.instance_dir(&instance.id)?;
        let path = dir.join(INSTANCE_FILE);
        let json = serde_json::to_string_pretty(instance)?;
        let tmp = dir.join("instance.json.tmp");
        std::fs::write(&tmp, json)?;
        // Windows rename over an existing file fails; remove first.
        if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
        std::fs::rename(&tmp, &path)?;
        self.sync_index(instance)
    }

    fn sync_index(&self, instance: &Instance) -> Result<()> {
        let path = self
            .instance_dir(&instance.id)?
            .to_string_lossy()
            .to_string();
        self.db.with(|c| {
            c.execute(
                "INSERT INTO instance_index(id, name, path, mc_version, loader, favorite, created_at, last_played_at, playtime_secs, edition, loader_version, icon, accent, group_name, sort_order)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(id) DO UPDATE SET
                    name = excluded.name, path = excluded.path, mc_version = excluded.mc_version,
                    loader = excluded.loader, favorite = excluded.favorite,
                    last_played_at = excluded.last_played_at, playtime_secs = excluded.playtime_secs,
                    edition = excluded.edition, loader_version = excluded.loader_version,
                    icon = excluded.icon, accent = excluded.accent, group_name = excluded.group_name,
                    sort_order = excluded.sort_order",
                params![
                    instance.id,
                    instance.name,
                    path,
                    instance.mc_version,
                    instance.loader.as_str(),
                    instance.favorite as i64,
                    instance.created_at,
                    instance.last_played_at,
                    instance.playtime_secs as i64,
                    instance.edition,
                    instance.loader_version,
                    instance.icon,
                    instance.accent,
                    instance.group,
                    instance.sort_order,
                ],
            )?;
            Ok(())
        })
    }

    /// Move an instance folder to the trash folder (recoverable manually).
    /// Falls back to permanent deletion if the move fails.
    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.instance_dir(id)?;
        if !dir.is_dir() {
            return Err(LauncherError::NotFound(format!("instance {id}")));
        }
        std::fs::create_dir_all(self.paths.trash_dir())?;
        let target = self.paths.trash_dir().join(format!("{id}-{}", now_unix()));
        match std::fs::rename(&dir, &target) {
            Ok(()) => {}
            Err(_) => {
                std::fs::remove_dir_all(&dir)?;
            }
        }
        self.db.with(|c| {
            c.execute("DELETE FROM instance_index WHERE id = ?1", params![id])?;
            Ok(())
        })
    }

    /// Copy an instance (including its game directory) under a new id.
    pub fn duplicate(&self, id: &str, new_name: Option<&str>) -> Result<Instance> {
        let source = self.get(id)?;
        let src_dir = self.instance_dir(id)?;
        let mut copy = Instance {
            id: uuid::Uuid::new_v4().to_string(),
            name: new_name
                .map(str::to_string)
                .unwrap_or_else(|| format!("{} (copy)", source.name)),
            created_at: now_rfc3339(),
            last_played_at: None,
            playtime_secs: 0,
            sort_order: source.sort_order + 1,
            ..source.clone()
        };
        copy = copy.sanitize();
        let dest_dir = self.instance_dir(&copy.id)?;
        copy_dir_recursive(&src_dir, &dest_dir)?;
        // Remove the stale instance.json before writing the new one.
        let _ = std::fs::remove_file(dest_dir.join(INSTANCE_FILE));
        self.write(&copy)?;
        Ok(copy)
    }

    pub fn rename(&self, id: &str, new_name: &str) -> Result<Instance> {
        let new_name = new_name.trim();
        if new_name.is_empty() {
            return Err(LauncherError::InvalidInput(
                "Instance name cannot be empty.".into(),
            ));
        }
        let mut inst = self.get(id)?;
        inst.name = new_name.to_string();
        self.save(&inst)?;
        Ok(inst)
    }

    /// Add play time (seconds) and update `last_played_at`.
    pub fn record_playtime(&self, id: &str, secs: u64) -> Result<Instance> {
        let mut inst = self.get(id)?;
        inst.playtime_secs = inst.playtime_secs.saturating_add(secs);
        inst.last_played_at = Some(now_rfc3339());
        self.save(&inst)?;
        Ok(inst)
    }

    /// Mark "last played now" (used when a launch starts).
    pub fn touch_last_played(&self, id: &str) -> Result<Instance> {
        let mut inst = self.get(id)?;
        inst.last_played_at = Some(now_rfc3339());
        self.save(&inst)?;
        Ok(inst)
    }

    /// Persist a manual ordering.
    pub fn reorder(&self, ordered_ids: &[String]) -> Result<()> {
        for (i, id) in ordered_ids.iter().enumerate() {
            if !Instance::is_valid_id(id) || !self.exists(id) {
                continue;
            }
            let mut inst = self.get(id)?;
            inst.sort_order = i as i64;
            self.save(&inst)?;
        }
        Ok(())
    }

    /// Next free sort order (max + 1).
    pub fn next_sort_order(&self) -> i64 {
        self.list()
            .map(|list| list.iter().map(|i| i.sort_order).max().unwrap_or(-1) + 1)
            .unwrap_or(0)
    }

    /// Entries in the SQLite index (used by tests and diagnostics).
    pub fn index_rows(&self) -> Result<Vec<(String, String, String, LoaderKind)>> {
        self.db.with(|c| {
            let mut stmt = c.prepare(
                "SELECT id, name, edition, loader FROM instance_index ORDER BY sort_order ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    LoaderKind::parse(&r.get::<_, String>(3)?).unwrap_or(LoaderKind::Vanilla),
                ))
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
    }
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_recursive(&from, &to)?;
        } else if ty.is_file() {
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, InstanceStore) {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_root(dir.path());
        paths.ensure().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        (dir, InstanceStore::new(paths, db))
    }

    #[test]
    fn create_list_get_save() {
        let (_dir, store) = store();
        let mut inst = Instance::new("Alpha", "1.21.1");
        inst.sort_order = store.next_sort_order();
        let created = store.create(inst.clone()).unwrap();
        assert!(created.dir(store.paths()).join("minecraft").is_dir());
        assert!(store.exists(&created.id));
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Alpha");

        let mut fetched = store.get(&created.id).unwrap();
        fetched.notes = "hello".into();
        fetched.favorite = true;
        store.save(&fetched).unwrap();
        assert_eq!(store.get(&created.id).unwrap().notes, "hello");
        assert!(store.get(&created.id).unwrap().favorite);

        let rows = store.index_rows().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, "Alpha");
        assert_eq!(rows[0].2, "java");
    }

    #[test]
    fn rejects_bad_ids() {
        let (_dir, store) = store();
        assert!(store.get("../etc").is_err());
        assert!(store.get("nope").is_err());
        let mut inst = Instance::new("Bad", "1.21");
        inst.id = "../evil".into();
        assert!(store.create(inst).is_err());
    }

    #[test]
    fn duplicate_copies_game_dir_with_new_id() {
        let (_dir, store) = store();
        let inst = store.create(Instance::new("Orig", "1.20.4")).unwrap();
        std::fs::write(
            inst.game_dir(store.paths()).join("options.txt"),
            b"lang:en_us",
        )
        .unwrap();
        let copy = store.duplicate(&inst.id, None).unwrap();
        assert_ne!(copy.id, inst.id);
        assert_eq!(copy.name, "Orig (copy)");
        assert_eq!(copy.playtime_secs, 0);
        assert_eq!(
            std::fs::read(copy.game_dir(store.paths()).join("options.txt")).unwrap(),
            b"lang:en_us"
        );
        assert_eq!(store.list().unwrap().len(), 2);
    }

    #[test]
    fn delete_moves_to_trash() {
        let (_dir, store) = store();
        let inst = store.create(Instance::new("Gone", "1.21")).unwrap();
        store.delete(&inst.id).unwrap();
        assert!(!store.exists(&inst.id));
        assert!(store.list().unwrap().is_empty());
        let trash: Vec<_> = std::fs::read_dir(store.paths().trash_dir())
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(trash.len(), 1);
        assert!(store.index_rows().unwrap().is_empty());
    }

    #[test]
    fn rename_playtime_and_reorder() {
        let (_dir, store) = store();
        let a = store.create(Instance::new("A", "1.21")).unwrap();
        let mut b_inst = Instance::new("B", "1.21");
        b_inst.sort_order = 1;
        let b = store.create(b_inst).unwrap();
        let renamed = store.rename(&a.id, "A2").unwrap();
        assert_eq!(renamed.name, "A2");
        assert!(store.rename(&a.id, "   ").is_err());
        let played = store.record_playtime(&a.id, 125).unwrap();
        assert_eq!(played.playtime_secs, 125);
        assert!(played.last_played_at.is_some());
        store.reorder(&[b.id.clone(), a.id.clone()]).unwrap();
        let list = store.list().unwrap();
        assert_eq!(list[0].id, b.id);
        assert_eq!(list[1].id, a.id);
    }

    #[test]
    fn corrupt_files_are_ignored() {
        let (_dir, store) = store();
        let junk = store.paths().instances_dir().join("junk");
        std::fs::create_dir_all(&junk).unwrap();
        std::fs::write(junk.join(INSTANCE_FILE), b"not json").unwrap();
        let inst = store.create(Instance::new("Good", "1.21")).unwrap();
        let list = store.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, inst.id);
    }
}
