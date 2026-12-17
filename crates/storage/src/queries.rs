//! Read queries used by the UI. All ranges are half-open [from, to) in UTC ms.

use rusqlite::params;
use serde::Serialize;

use crate::{Millis, Store};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppUsage {
    pub application_id: i64,
    pub display_name: String,
    pub active_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppNetwork {
    pub application_id: i64,
    pub display_name: String,
    pub is_tunnel: bool,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostEvidence {
    pub hostname: String,
    /// "dns_etw" = this app (or another app) was observed resolving it.
    pub source: String,
    /// True when the observing process is the same app as the connection.
    pub same_app: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionView {
    pub application_id: i64,
    pub display_name: String,
    /// Clipped to the requested range.
    pub started_at: Millis,
    pub ended_at: Millis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NetworkPoint {
    pub bucket_start: Millis,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectionView {
    pub display_name: String,
    pub remote_address: String,
    pub remote_port: u16,
    pub first_seen_at: Millis,
    pub last_seen_at: Millis,
    pub state: u32,
    pub host: Option<HostEvidence>,
}

impl Store {
    /// Active time per app, with sessions clipped to the range so a session
    /// spanning midnight is split correctly between days.
    pub fn usage_by_app(&self, from: Millis, to: Millis) -> anyhow::Result<Vec<AppUsage>> {
        let mut st = self.conn.prepare_cached(
            "SELECT a.id, a.display_name,
                    SUM(MIN(s.ended_at, ?2) - MAX(s.started_at, ?1)) AS ms
             FROM usage_sessions s JOIN applications a ON a.id = s.application_id
             WHERE s.started_at < ?2 AND s.ended_at > ?1
             GROUP BY a.id ORDER BY ms DESC",
        )?;
        let rows = st.query_map(params![from, to], |r| {
            Ok(AppUsage {
                application_id: r.get(0)?,
                display_name: r.get(1)?,
                active_ms: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn total_active_ms(&self, from: Millis, to: Millis) -> anyhow::Result<i64> {
        Ok(self
            .usage_by_app(from, to)?
            .iter()
            .map(|u| u.active_ms)
            .sum())
    }

    /// Bytes per app from minute + hour tables (never overlapping: rollup
    /// moves rows). Hour buckets are attributed whole to the range they start in.
    pub fn network_by_app(&self, from: Millis, to: Millis) -> anyhow::Result<Vec<AppNetwork>> {
        let mut st = self.conn.prepare_cached(
            "SELECT a.id, a.display_name, a.is_tunnel, SUM(b.bytes_sent), SUM(b.bytes_recv)
             FROM (SELECT application_id, bytes_sent, bytes_recv FROM network_minute WHERE bucket_start >= ?1 AND bucket_start < ?2
                   UNION ALL
                   SELECT application_id, bytes_sent, bytes_recv FROM network_hour WHERE bucket_start >= ?1 AND bucket_start < ?2) b
             JOIN applications a ON a.id = b.application_id
             GROUP BY a.id ORDER BY SUM(b.bytes_recv) + SUM(b.bytes_sent) DESC",
        )?;
        let rows = st.query_map(params![from, to], |r| {
            Ok(AppNetwork {
                application_id: r.get(0)?,
                display_name: r.get(1)?,
                is_tunnel: r.get(2)?,
                bytes_sent: r.get(3)?,
                bytes_recv: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// (sent, recv) across apps, excluding VPN tunnel transport to avoid
    /// counting encapsulated traffic twice.
    pub fn network_totals(&self, from: Millis, to: Millis) -> anyhow::Result<(i64, i64)> {
        Ok(self
            .network_by_app(from, to)?
            .iter()
            .filter(|a| !a.is_tunnel)
            .fold((0, 0), |acc, a| {
                (acc.0 + a.bytes_sent, acc.1 + a.bytes_recv)
            }))
    }

    /// Most recently seen connections with the best available hostname
    /// evidence: a DNS answer observed for the same app wins over one from
    /// another process.
    pub fn recent_connections(&self, limit: u32) -> anyhow::Result<Vec<ConnectionView>> {
        let mut st = self.conn.prepare_cached(
            "SELECT a.display_name, c.remote_address, c.remote_port, c.first_seen_at, c.last_seen_at, c.state,
                    d.hostname, d.source, d.application_id = c.application_id
             FROM connections c
             JOIN applications a ON a.id = c.application_id
             LEFT JOIN dns_observations d ON d.id = (
                 SELECT id FROM dns_observations
                 WHERE address = c.remote_address
                 ORDER BY (application_id IS c.application_id) DESC, observed_at DESC LIMIT 1)
             ORDER BY c.last_seen_at DESC LIMIT ?1",
        )?;
        let rows = st.query_map([limit], |r| {
            let hostname: Option<String> = r.get(6)?;
            Ok(ConnectionView {
                display_name: r.get(0)?,
                remote_address: r.get(1)?,
                remote_port: r.get(2)?,
                first_seen_at: r.get(3)?,
                last_seen_at: r.get(4)?,
                state: r.get(5)?,
                host: match hostname {
                    Some(h) => Some(HostEvidence {
                        hostname: h,
                        source: r.get(7)?,
                        same_app: r.get::<_, Option<bool>>(8)?.unwrap_or(false),
                    }),
                    None => None,
                },
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Sessions overlapping the range, clipped, oldest first.
    pub fn sessions_in_range(
        &self,
        from: Millis,
        to: Millis,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionView>> {
        let mut st = self.conn.prepare_cached(
            "SELECT a.id, a.display_name, MAX(s.started_at, ?1), MIN(s.ended_at, ?2)
             FROM usage_sessions s JOIN applications a ON a.id = s.application_id
             WHERE s.started_at < ?2 AND s.ended_at > ?1
             ORDER BY s.started_at LIMIT ?3",
        )?;
        let rows = st.query_map(params![from, to, limit], |r| {
            Ok(SessionView {
                application_id: r.get(0)?,
                display_name: r.get(1)?,
                started_at: r.get(2)?,
                ended_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Network time series (tunnel transport excluded), bucketed by `bucket_ms`
    /// (>= 60 000). Buckets are aligned to `from`.
    pub fn network_series(
        &self,
        from: Millis,
        to: Millis,
        bucket_ms: i64,
    ) -> anyhow::Result<Vec<NetworkPoint>> {
        anyhow::ensure!(bucket_ms >= 60_000, "bucket must be at least one minute");
        let mut st = self.conn.prepare_cached(
            "SELECT ?1 + ((b.bucket_start - ?1) / ?3) * ?3 AS k, SUM(b.bytes_sent), SUM(b.bytes_recv)
             FROM (SELECT application_id, bucket_start, bytes_sent, bytes_recv FROM network_minute WHERE bucket_start >= ?1 AND bucket_start < ?2
                   UNION ALL
                   SELECT application_id, bucket_start, bytes_sent, bytes_recv FROM network_hour WHERE bucket_start >= ?1 AND bucket_start < ?2) b
             JOIN applications a ON a.id = b.application_id AND a.is_tunnel = 0
             GROUP BY k ORDER BY k",
        )?;
        let rows = st.query_map(params![from, to, bucket_ms], |r| {
            Ok(NetworkPoint {
                bucket_start: r.get(0)?,
                bytes_sent: r.get(1)?,
                bytes_recv: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn count_connections(&self, from: Millis, to: Millis) -> anyhow::Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM connections WHERE last_seen_at >= ?1 AND first_seen_at < ?2",
            [from, to],
            |r| r.get(0),
        )?)
    }
}
