//! Alerts, data clearing, global search, settings access and export rows.

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::{Millis, Retention, Store};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AlertRow {
    pub id: i64,
    pub kind: String,
    pub application_id: Option<i64>,
    pub display_name: Option<String>,
    pub title: String,
    pub detail: String,
    pub created_at: Millis,
    pub read_at: Option<Millis>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClearScope {
    /// Connections and DNS evidence.
    Connections,
    /// Foreground usage sessions.
    Usage,
    /// Per-app byte counters.
    Network,
    Alerts,
    /// Everything except settings.
    All,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SearchResults {
    pub apps: Vec<SearchApp>,
    pub hosts: Vec<SearchHost>,
    pub addresses: Vec<SearchAddress>,
    pub ports: Vec<SearchPort>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchApp {
    pub application_id: i64,
    pub display_name: String,
    pub exe_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchHost {
    pub hostname: String,
    pub addresses: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchAddress {
    pub address: String,
    pub connections: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SearchPort {
    pub port: u16,
    pub connections: i64,
}

/// Typed cell for exports; formatting (CSV/JSON, time zones) happens in the UI backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cell {
    Int(i64),
    Text(String),
    Time(Millis),
    Null,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    Usage,
    Network,
    Connections,
    Applications,
}

impl ExportKind {
    /// Exactly the columns exported — nothing hidden is included.
    pub fn headers(self) -> &'static [&'static str] {
        match self {
            Self::Usage => &[
                "application",
                "executable",
                "pid",
                "started_at",
                "ended_at",
                "duration_ms",
            ],
            Self::Network => &[
                "application",
                "executable",
                "bucket_start",
                "bucket",
                "protocol",
                "bytes_sent",
                "bytes_received",
            ],
            Self::Connections => &[
                "application",
                "executable",
                "pid",
                "protocol",
                "local_address",
                "local_port",
                "remote_address",
                "remote_port",
                "first_seen_at",
                "last_seen_at",
                "tcp_state",
                "observed_dns",
            ],
            Self::Applications => &[
                "application",
                "executable",
                "path",
                "first_seen_at",
                "last_seen_at",
                "is_vpn_transport",
            ],
        }
    }
}

fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

impl Store {
    // ---- alerts ----------------------------------------------------------

    pub fn insert_alert(
        &self,
        kind: &str,
        app_id: Option<i64>,
        title: &str,
        detail: &str,
        now: Millis,
    ) -> anyhow::Result<i64> {
        self.conn.execute(
            "INSERT INTO alerts(kind, application_id, title, detail, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind, app_id, title, detail, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Time of the latest alert of `kind` for `app_id` (cooldown checks).
    pub fn last_alert_at(&self, kind: &str, app_id: Option<i64>) -> anyhow::Result<Option<Millis>> {
        Ok(self
            .conn
            .query_row(
                "SELECT MAX(created_at) FROM alerts WHERE kind = ?1 AND application_id IS ?2",
                params![kind, app_id],
                |r| r.get(0),
            )
            .optional()?
            .flatten())
    }

    pub fn app_id_by_key(&self, identity_key: &str) -> anyhow::Result<Option<(i64, String)>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, display_name FROM applications WHERE identity_key = ?1",
                [identity_key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?)
    }

    /// Foreground ms for one app since `from` (sessions clipped).
    pub fn app_usage_since(&self, app_id: i64, from: Millis) -> anyhow::Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(ended_at - MAX(started_at, ?2)), 0) FROM usage_sessions
             WHERE application_id = ?1 AND ended_at > ?2",
            params![app_id, from],
            |r| r.get(0),
        )?)
    }

    pub fn list_alerts(&self, limit: u32) -> anyhow::Result<Vec<AlertRow>> {
        let mut st = self.conn.prepare_cached(
            "SELECT al.id, al.kind, al.application_id, a.display_name, al.title, al.detail, al.created_at, al.read_at
             FROM alerts al LEFT JOIN applications a ON a.id = al.application_id
             ORDER BY al.created_at DESC, al.id DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit.min(1000)], |r| {
            Ok(AlertRow {
                id: r.get(0)?,
                kind: r.get(1)?,
                application_id: r.get(2)?,
                display_name: r.get(3)?,
                title: r.get(4)?,
                detail: r.get(5)?,
                created_at: r.get(6)?,
                read_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn unread_alerts(&self) -> anyhow::Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM alerts WHERE read_at IS NULL",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn mark_alerts_read(&self, now: Millis) -> anyhow::Result<usize> {
        Ok(self.conn.execute(
            "UPDATE alerts SET read_at = ?1 WHERE read_at IS NULL",
            [now],
        )?)
    }

    // ---- data management -------------------------------------------------

    /// Deletes one category of data in a single transaction; returns rows removed.
    pub fn clear(&mut self, scope: ClearScope) -> anyhow::Result<usize> {
        let tables: &[&str] = match scope {
            ClearScope::Connections => &["dns_observations", "connections"],
            ClearScope::Usage => &["usage_sessions"],
            ClearScope::Network => &["network_minute", "network_hour", "interface_minute"],
            ClearScope::Alerts => &["alerts"],
            ClearScope::All => &[
                "alerts",
                "dns_observations",
                "connections",
                "usage_sessions",
                "network_minute",
                "network_hour",
                "interface_minute",
                "applications",
            ],
        };
        let tx = self.conn.transaction()?;
        let mut n = 0;
        for t in tables {
            // Table names come from the fixed list above.
            n += tx.execute(&format!("DELETE FROM {t}"), [])?;
        }
        tx.commit()?;
        if scope == ClearScope::All {
            // Give the space back to the OS; best effort (fails harmlessly in-memory).
            let _ = self.conn.execute_batch("VACUUM");
        }
        Ok(n)
    }

    pub fn settings(&self) -> anyhow::Result<Vec<(String, String)>> {
        let mut st = self
            .conn
            .prepare_cached("SELECT key, value FROM settings ORDER BY key")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Retention from settings (`retention.*_days`), falling back to defaults.
    pub fn retention(&self) -> anyhow::Result<Retention> {
        let d = Retention::default();
        let days = |k: &str, def: i64| -> anyhow::Result<i64> {
            Ok(self
                .get_setting(k)?
                .and_then(|v| v.parse::<i64>().ok())
                .filter(|v| (1..=3650).contains(v))
                .unwrap_or(def))
        };
        Ok(Retention {
            minute_network_days: days("retention.minute_network_days", d.minute_network_days)?,
            hour_network_days: days("retention.hour_network_days", d.hour_network_days)?,
            connection_days: days("retention.connection_days", d.connection_days)?,
            dns_days: days("retention.dns_days", d.dns_days)?,
            session_days: self
                .get_setting("retention.session_days")?
                .and_then(|v| v.parse::<i64>().ok())
                .filter(|v| (1..=3650).contains(v)),
        })
    }

    // ---- global search ---------------------------------------------------

    pub fn search(&self, q: &str, limit: u32) -> anyhow::Result<SearchResults> {
        let q = q.trim();
        if q.is_empty() || q.len() > 200 {
            return Ok(SearchResults::default());
        }
        let lower = q.to_lowercase();
        let end = format!("{lower}\u{10FFFF}");
        let limit = limit.min(50);
        let mut out = SearchResults::default();

        let mut st = self.conn.prepare_cached(
            "SELECT id, display_name, exe_name FROM applications
             WHERE display_name LIKE ?1 ESCAPE '\\' OR exe_name LIKE ?1 ESCAPE '\\'
             ORDER BY last_seen_at DESC LIMIT ?2",
        )?;
        out.apps = st
            .query_map(params![format!("%{}%", like_escape(&lower)), limit], |r| {
                Ok(SearchApp {
                    application_id: r.get(0)?,
                    display_name: r.get(1)?,
                    exe_name: r.get(2)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut st = self.conn.prepare_cached(
            "SELECT hostname, COUNT(DISTINCT address) FROM dns_observations
             WHERE hostname >= ?1 AND hostname < ?2 GROUP BY hostname ORDER BY hostname LIMIT ?3",
        )?;
        out.hosts = st
            .query_map(params![lower, end, limit], |r| {
                Ok(SearchHost {
                    hostname: r.get(0)?,
                    addresses: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        let mut st = self.conn.prepare_cached(
            "SELECT remote_address, COUNT(*) FROM connections
             WHERE remote_address >= ?1 AND remote_address < ?2 GROUP BY remote_address ORDER BY COUNT(*) DESC LIMIT ?3",
        )?;
        out.addresses = st
            .query_map(params![lower, end, limit], |r| {
                Ok(SearchAddress {
                    address: r.get(0)?,
                    connections: r.get(1)?,
                })
            })?
            .collect::<Result<_, _>>()?;

        if let Ok(port) = q.parse::<u16>() {
            let n: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM connections WHERE remote_port = ?1",
                [port],
                |r| r.get(0),
            )?;
            if n > 0 {
                out.ports.push(SearchPort {
                    port,
                    connections: n,
                });
            }
        }
        Ok(out)
    }

    // ---- export ------------------------------------------------------------

    /// Streams export rows for [from, to) to `emit`; returns the row count.
    pub fn export(
        &self,
        kind: ExportKind,
        from: Millis,
        to: Millis,
        emit: &mut dyn FnMut(&[Cell]) -> anyhow::Result<()>,
    ) -> anyhow::Result<u64> {
        let sql = match kind {
            ExportKind::Usage => {
                "SELECT a.display_name, a.exe_name, s.pid, s.started_at, s.ended_at, s.ended_at - s.started_at
                 FROM usage_sessions s JOIN applications a ON a.id = s.application_id
                 WHERE s.started_at < ?2 AND s.ended_at > ?1 ORDER BY s.started_at"
            }
            ExportKind::Network => {
                "SELECT a.display_name, a.exe_name, b.bucket_start, b.size, CASE b.protocol WHEN 0 THEN 'tcp' ELSE 'udp' END, b.bytes_sent, b.bytes_recv
                 FROM (SELECT application_id, bucket_start, 'minute' AS size, protocol, bytes_sent, bytes_recv FROM network_minute WHERE bucket_start >= ?1 AND bucket_start < ?2
                       UNION ALL
                       SELECT application_id, bucket_start, 'hour', protocol, bytes_sent, bytes_recv FROM network_hour WHERE bucket_start >= ?1 AND bucket_start < ?2) b
                 JOIN applications a ON a.id = b.application_id ORDER BY b.bucket_start, a.display_name"
            }
            ExportKind::Connections => {
                "SELECT a.display_name, a.exe_name, c.pid, CASE c.protocol WHEN 0 THEN 'tcp' ELSE 'udp' END, c.local_address, c.local_port,
                        c.remote_address, c.remote_port, c.first_seen_at, c.last_seen_at, c.state,
                        (SELECT hostname FROM dns_observations d WHERE d.address = c.remote_address AND d.application_id IS c.application_id
                         ORDER BY observed_at DESC LIMIT 1)
                 FROM connections c JOIN applications a ON a.id = c.application_id
                 WHERE c.last_seen_at >= ?1 AND c.first_seen_at < ?2 ORDER BY c.first_seen_at"
            }
            ExportKind::Applications => {
                "SELECT display_name, exe_name, exe_path, first_seen_at, last_seen_at, is_tunnel FROM applications
                 WHERE last_seen_at >= ?1 AND first_seen_at < ?2 ORDER BY display_name"
            }
        };
        let time_cols: &[usize] = match kind {
            ExportKind::Usage => &[3, 4],
            ExportKind::Network => &[2],
            ExportKind::Connections => &[8, 9],
            ExportKind::Applications => &[3, 4],
        };
        let width = kind.headers().len();
        let mut st = self.conn.prepare(sql)?;
        let mut rows = st.query(params![from, to])?;
        let mut n = 0u64;
        let mut cells = Vec::with_capacity(width);
        while let Some(r) = rows.next()? {
            cells.clear();
            for i in 0..width {
                use rusqlite::types::ValueRef;
                cells.push(match r.get_ref(i)? {
                    ValueRef::Integer(v) if time_cols.contains(&i) => Cell::Time(v),
                    ValueRef::Integer(v) => Cell::Int(v),
                    ValueRef::Text(t) => Cell::Text(String::from_utf8_lossy(t).into_owned()),
                    ValueRef::Null => Cell::Null,
                    ValueRef::Real(f) => Cell::Text(f.to_string()),
                    ValueRef::Blob(_) => Cell::Null,
                });
            }
            emit(&cells)?;
            n += 1;
        }
        Ok(n)
    }
}
