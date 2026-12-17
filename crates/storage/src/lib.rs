//! SQLite persistence for Netra.
//!
//! The collector is the only writer. It hands over a [`Batch`] every few
//! seconds and [`Store::write`] commits it in one transaction, so a crash loses
//! at most one batch and never leaves a half-written one. See docs/DATABASE.md.

mod connq;
mod explore;
mod identity;
mod manage;
mod migrate;
mod queries;
mod retention;
mod write;

pub use connq::{
    ConnSort, ConnectionFilter, ConnectionPage, ConnectionRow, Destination, IpFamily, MAX_PAGE,
};
pub use explore::{
    AppInfo, AppSummary, Bucket, InterfaceBucket, InterfaceTotal, MAX_EDGES, ProtocolTotal,
    SessionRow, check_edges,
};
pub use identity::AppIdentity;
pub use manage::{
    AlertRow, Cell, ClearScope, ExportKind, SearchAddress, SearchApp, SearchHost, SearchPort,
    SearchResults,
};
pub use queries::{AppNetwork, AppUsage, ConnectionView, HostEvidence, NetworkPoint, SessionView};
pub use retention::{CleanupReport, Retention};
pub use write::{
    Batch, ConnectionRecord, DnsRecord, InterfaceRecord, NetworkRecord, NewDestination, Protocol,
    SessionRecord, WriteOutcome,
};

use std::path::Path;

use anyhow::Context;
use rusqlite::Connection;

pub type Millis = i64;

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens (creating if needed) and migrates the database at `path`.
    pub fn open(path: &Path) -> anyhow::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        }
        let conn = Connection::open(path).with_context(|| format!("open {}", path.display()))?;
        Self::init(conn, true)
    }

    /// Read-only connection for the UI: never migrates or writes. Fails if
    /// the database is missing or its schema is newer than this build knows.
    pub fn open_read_only(path: &Path) -> anyhow::Result<Self> {
        use rusqlite::OpenFlags;
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .with_context(|| format!("open read-only {}", path.display()))?;
        conn.busy_timeout(std::time::Duration::from_secs(2))?;
        let store = Self { conn };
        let v = store.schema_version()?;
        anyhow::ensure!(
            v <= migrate::LATEST,
            "database schema v{v} is newer than this Netra build"
        );
        Ok(store)
    }

    pub fn open_in_memory() -> anyhow::Result<Self> {
        Self::init(Connection::open_in_memory()?, false)
    }

    fn init(conn: Connection, wal: bool) -> anyhow::Result<Self> {
        if wal {
            // WAL: readers (UI) never block the collector's writer.
            conn.pragma_update(None, "journal_mode", "WAL")?;
            // NORMAL in WAL mode is durable against app crashes; a power cut
            // may lose the last commit but cannot corrupt the database.
            conn.pragma_update(None, "synchronous", "NORMAL")?;
        }
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let mut store = Self { conn };
        migrate::run(&mut store.conn)?;
        Ok(store)
    }

    pub fn schema_version(&self) -> anyhow::Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?)
    }

    /// Consistent online copy (SQLite backup API; safe with WAL, unlike a file copy).
    pub fn backup_to(&self, dest: &Path) -> anyhow::Result<()> {
        let mut out = Connection::open(dest)?;
        let b = rusqlite::backup::Backup::new(&self.conn, &mut out)?;
        b.run_to_completion(256, std::time::Duration::from_millis(5), None)?;
        Ok(())
    }

    /// `PRAGMA integrity_check` == "ok".
    pub fn check_integrity(&self) -> anyhow::Result<bool> {
        let r: String = self
            .conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        Ok(r == "ok")
    }

    pub fn get_setting(&self, key: &str) -> anyhow::Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> anyhow::Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            (key, value),
        )?;
        Ok(())
    }

    pub fn set_status(&self, key: &str, value: &str, now: Millis) -> anyhow::Result<()> {
        self.conn.execute(
            "INSERT INTO collector_status(key, value, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            (key, value, now),
        )?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }
}

#[cfg(test)]
mod tests;
