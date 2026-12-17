//! Netra background collector.
//!
//! Threads: engine (main; sampling + state machine), writer (SQLite),
//! winevents (message loop), ipc (named pipe), ETW (ferrisetw).
//! Plain std threads + channels: every source is blocking/callback-based, so
//! an async runtime would add weight without removing any thread.

pub mod alerts;
pub mod config;
pub mod conntrack;
pub mod engine;
pub mod identities;
pub mod ifaces;
pub mod ipc;
pub mod logging;
pub mod task;
pub mod winevents;
pub mod writer;

use std::path::PathBuf;

pub type Millis = i64;

pub fn now_ms() -> Millis {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `%LOCALAPPDATA%\Netra` — per-user, never roamed.
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Netra")
}

pub fn default_db() -> PathBuf {
    data_dir().join("netra.db")
}
