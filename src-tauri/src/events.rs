//! Event names and helpers for forwarding launcher-core progress to the webview.

use launcher_core::events::{ProgressSink, ProgressUpdate};
use launcher_core::launch::process::{ConsoleLine, ConsoleSink};
use launcher_core::service::GameExit;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

use crate::state::TaskInfo;

/// Aggregate download/install progress.
pub const EVENT_PROGRESS: &str = "lapis://progress";
/// One line of game console output.
pub const EVENT_CONSOLE: &str = "lapis://console";
/// The game process exited (with optional crash analysis).
pub const EVENT_GAME_EXIT: &str = "lapis://game-exit";
/// A background task started, changed pid, or finished.
pub const EVENT_TASK: &str = "lapis://task";
/// Settings, accounts or instances changed elsewhere; the UI should refresh.
pub const EVENT_DATA_CHANGED: &str = "lapis://data-changed";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsoleEvent {
    pub instance_id: String,
    pub stream: String,
    pub line: String,
    pub timestamp_ms: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataChangedEvent {
    /// "settings" | "accounts" | "instances" | "mods"
    pub domain: String,
}

pub fn emit_progress(app: &AppHandle, update: &ProgressUpdate) {
    let _ = app.emit(EVENT_PROGRESS, update);
}

pub fn emit_task(app: &AppHandle, info: &TaskInfo) {
    let _ = app.emit(EVENT_TASK, info);
}

pub fn emit_console(app: &AppHandle, event: &ConsoleEvent) {
    let _ = app.emit(EVENT_CONSOLE, event);
}

pub fn emit_game_exit(app: &AppHandle, exit: &GameExit) {
    let _ = app.emit(EVENT_GAME_EXIT, exit);
}

pub fn emit_data_changed(app: &AppHandle, domain: &str) {
    let _ = app.emit(
        EVENT_DATA_CHANGED,
        DataChangedEvent {
            domain: domain.to_string(),
        },
    );
}

/// Build a [`ProgressSink`] that forwards updates to the webview.
pub fn progress_sink(app: &AppHandle) -> ProgressSink {
    let app = app.clone();
    ProgressSink::new(move |update| emit_progress(&app, &update))
}

/// Build a [`ConsoleSink`] for one instance that forwards lines to the webview.
pub fn console_sink(app: &AppHandle, instance_id: &str) -> ConsoleSink {
    let app = app.clone();
    let instance_id = instance_id.to_string();
    Arc::new(move |line: ConsoleLine| {
        emit_console(
            &app,
            &ConsoleEvent {
                instance_id: instance_id.clone(),
                stream: line.stream,
                line: line.line,
                timestamp_ms: line.timestamp_ms,
            },
        );
    })
}
