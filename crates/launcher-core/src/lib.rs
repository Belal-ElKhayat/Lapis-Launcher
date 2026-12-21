//! # launcher-core
//!
//! All logic for Lapis Launcher. This crate has **no UI or Tauri
//! dependencies**: it can be unit-tested headlessly and reused by any front
//! end. `src-tauri` is a thin command layer on top of [`Launcher`].
//!
//! ```text
//! accounts   ── Microsoft (device code, Xbox Live, XSTS, Minecraft services)
//!            └─ offline (MD5 v3 UUID, gated behind a verified owner)
//! versions   ── manifest cache, version JSON, rules, libraries, assets
//! download   ── bounded queue, resume, retries, hash verification, progress
//! java       ── detection and automatic runtime download (Mojang, Adoptium)
//! launch     ── arguments, classpath, natives, process spawn, crash analysis
//! instances  ── model, store (JSON + SQLite index), export/import
//! loaders    ── Fabric, Quilt, NeoForge, Forge
//! modrinth   ── API v2 client, mod install with dependencies, .mrpack
//! editions   ── `Edition` trait extension point (Horizon / Bedrock stubs)
//! service    ── [`Launcher`]: facade that ties everything together
//! ```

pub mod accounts;
pub mod archive;
pub mod brand;
pub mod db;
pub mod download;
pub mod editions;
pub mod error;
pub mod events;
pub mod http;
pub mod instances;
pub mod java;
pub mod launch;
pub mod loaders;
pub mod modrinth;
pub mod paths;
pub mod service;
pub mod settings;
pub mod time;
pub mod versions;

pub use error::{LauncherError, Result};
pub use service::Launcher;
