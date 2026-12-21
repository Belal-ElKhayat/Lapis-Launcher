//! Typed errors for the whole launcher core.
//!
//! The error type serializes to `{ code, message }` so the UI can show a
//! friendly message and optionally translate it by `code`.

use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum LauncherError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("network error: {0}")]
    Network(String),
    #[error("server replied HTTP {status} for {url}")]
    HttpStatus { status: u16, url: String },
    #[error("hash mismatch for {path}: expected {expected}, got {actual}")]
    HashMismatch {
        path: String,
        expected: String,
        actual: String,
    },
    #[error("the task was cancelled")]
    Cancelled,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
    #[error("{0}")]
    Account(String),
    #[error("{0}")]
    Auth(String),
    #[error("Java error: {0}")]
    Java(String),
    #[error("not supported: {0}")]
    Unsupported(String),
    #[error("archive error: {0}")]
    Archive(String),
    #[error("{0}")]
    Other(String),
}

impl LauncherError {
    /// Stable machine-readable code for the UI.
    pub fn code(&self) -> &'static str {
        match self {
            LauncherError::Io(_) => "io",
            LauncherError::Json(_) => "json",
            LauncherError::Database(_) => "database",
            LauncherError::Network(_) => "network",
            LauncherError::HttpStatus { .. } => "http_status",
            LauncherError::HashMismatch { .. } => "hash_mismatch",
            LauncherError::Cancelled => "cancelled",
            LauncherError::NotFound(_) => "not_found",
            LauncherError::InvalidInput(_) => "invalid_input",
            LauncherError::Account(_) => "account",
            LauncherError::Auth(_) => "auth",
            LauncherError::Java(_) => "java",
            LauncherError::Unsupported(_) => "unsupported",
            LauncherError::Archive(_) => "archive",
            LauncherError::Other(_) => "other",
        }
    }
}

impl Serialize for LauncherError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut s = serializer.serialize_struct("LauncherError", 2)?;
        s.serialize_field("code", self.code())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

pub type Result<T> = std::result::Result<T, LauncherError>;

/// Convenience constructor for `LauncherError::Other`.
pub fn other(msg: impl Into<String>) -> LauncherError {
    LauncherError::Other(msg.into())
}

/// Convenience constructor for `LauncherError::InvalidInput`.
pub fn invalid(msg: impl Into<String>) -> LauncherError {
    LauncherError::InvalidInput(msg.into())
}
