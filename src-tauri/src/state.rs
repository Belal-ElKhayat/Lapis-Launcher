//! Shared application state for the Tauri command layer.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use launcher_core::db::Database;
use launcher_core::error::LauncherError;
use launcher_core::time::now_unix;
use launcher_core::{paths::AppPaths, Launcher};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

/// Lifecycle information about a background task, mirrored to the UI.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TaskInfo {
    pub id: String,
    /// "install" | "launch" | "mod" | "modpack" | "import" | "export"
    pub kind: String,
    pub label: String,
    pub instance_id: Option<String>,
    /// "running" | "done" | "failed" | "cancelled"
    pub status: String,
    pub error: Option<String>,
    pub pid: Option<u32>,
    pub created_at: i64,
    pub finished_at: Option<i64>,
}

struct TaskEntry {
    info: TaskInfo,
    token: CancellationToken,
}

/// Registry of cancellable background tasks.
pub struct TaskRegistry {
    inner: Mutex<HashMap<String, TaskEntry>>,
}

impl TaskRegistry {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    pub fn register(&self, info: TaskInfo, token: CancellationToken) {
        self.inner
            .lock()
            .unwrap()
            .insert(info.id.clone(), TaskEntry { info, token });
    }

    pub fn set_pid(&self, id: &str, pid: Option<u32>) {
        if let Some(entry) = self.inner.lock().unwrap().get_mut(id) {
            entry.info.pid = pid;
        }
    }

    /// Current info for a task, if it is still registered.
    pub fn snapshot(&self, id: &str) -> Option<TaskInfo> {
        self.inner.lock().unwrap().get(id).map(|e| e.info.clone())
    }

    /// Mark a task finished, remove it from the registry and return the final info.
    pub fn finish(&self, id: &str, status: &str, error: Option<String>) -> Option<TaskInfo> {
        let mut inner = self.inner.lock().unwrap();
        let entry = inner.remove(id)?;
        let mut info = entry.info;
        info.status = status.to_string();
        info.error = error;
        info.pid = None;
        info.finished_at = Some(now_unix());
        Some(info)
    }

    /// Cancel a task. Returns the PID of a running game, if any.
    pub fn cancel(&self, id: &str) -> Option<u32> {
        let inner = self.inner.lock().unwrap();
        let entry = inner.get(id)?;
        entry.token.cancel();
        entry.info.pid
    }

    pub fn list(&self) -> Vec<TaskInfo> {
        self.inner
            .lock()
            .unwrap()
            .values()
            .map(|e| e.info.clone())
            .collect()
    }

    pub fn cancel_all(&self) {
        for entry in self.inner.lock().unwrap().values() {
            entry.token.cancel();
        }
    }
}

impl Default for TaskRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Top-level state managed by Tauri.
pub struct AppState {
    launcher: Mutex<Option<Arc<Launcher>>>,
    pub tasks: TaskRegistry,
    pub games: Mutex<HashMap<String, u32>>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            launcher: Mutex::new(None),
            tasks: TaskRegistry::new(),
            games: Mutex::new(HashMap::new()),
        }
    }

    /// Lazily initialize the launcher core on first use.
    pub fn launcher(&self) -> Result<Arc<Launcher>, LauncherError> {
        let mut guard = self.launcher.lock().unwrap();
        if let Some(l) = guard.as_ref() {
            return Ok(l.clone());
        }
        let paths = AppPaths::discover();
        paths.ensure()?;
        let db = Arc::new(Database::open(&paths.db_path())?);
        let launcher = Arc::new(Launcher::new(paths, db)?);
        *guard = Some(launcher.clone());
        Ok(launcher)
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

/// Kill a process by PID (used by "Stop game" and task cancellation).
pub fn kill_pid(pid: u32) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .output();
    }
}
