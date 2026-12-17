//! Queries behind the Activity, Applications, Application Details and
//! Network pages. Ranges are half-open [from, to) in UTC ms.
//!
//! Series take explicit bucket *edges* computed by the caller in the user's
//! local time zone (local midnights / hours), so DST days are 23 or 25 hours
//! and nothing here needs to know the time zone.

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Millis, Store};

pub const MAX_EDGES: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppSummary {
    pub application_id: i64,
    pub display_name: String,
    pub exe_name: String,
    pub is_tunnel: bool,
    pub active_ms: i64,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
    pub connections: i64,
    /// Latest foreground use or connection sighting inside the range.
    pub last_activity_at: Option<Millis>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppInfo {
    pub application_id: i64,
    pub display_name: String,
    pub exe_name: String,
    pub exe_path: Option<String>,
    pub publisher: Option<String>,
    pub is_tunnel: bool,
    pub first_seen_at: Millis,
    pub last_seen_at: Millis,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bucket {
    pub start: Millis,
    pub end: Millis,
    pub active_ms: i64,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProtocolTotal {
    /// "tcp" | "udp"
    pub protocol: &'static str,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionRow {
    pub application_id: i64,
    pub display_name: String,
    pub pid: u32,
    /// Clipped to the range.
    pub started_at: Millis,
    pub ended_at: Millis,
}

/// Validates bucket edges: 2..=MAX_EDGES strictly increasing timestamps.
pub fn check_edges(edges: &[Millis]) -> anyhow::Result<()> {
    anyhow::ensure!(
        (2..=MAX_EDGES).contains(&edges.len()),
        "need 2..={MAX_EDGES} bucket edges"
    );
    anyhow::ensure!(
        edges.windows(2).all(|w| w[0] < w[1]),
        "bucket edges must be strictly increasing"
    );
    Ok(())
}

/// Index of the bucket containing `t` (edges[i] <= t < edges[i+1]).
fn bucket_of(edges: &[Millis], t: Millis) -> Option<usize> {
    let i = edges.partition_point(|&e| e <= t);
    (i > 0 && i < edges.len()).then(|| i - 1)
}

impl Store {
    pub fn app_summaries(&self, from: Millis, to: Millis) -> anyhow::Result<Vec<AppSummary>> {
        let mut st = self.conn.prepare_cached(
            "WITH u AS (
                 SELECT application_id, SUM(MIN(ended_at, ?2) - MAX(started_at, ?1)) AS ms, MAX(MIN(ended_at, ?2)) AS last_used
                 FROM usage_sessions WHERE started_at < ?2 AND ended_at > ?1 GROUP BY application_id),
             n AS (
                 SELECT application_id, SUM(bytes_sent) AS s, SUM(bytes_recv) AS r FROM (
                     SELECT application_id, bytes_sent, bytes_recv FROM network_minute WHERE bucket_start >= ?1 AND bucket_start < ?2
                     UNION ALL
                     SELECT application_id, bytes_sent, bytes_recv FROM network_hour WHERE bucket_start >= ?1 AND bucket_start < ?2)
                 GROUP BY application_id),
             c AS (
                 SELECT application_id, COUNT(*) AS cnt, MAX(MIN(last_seen_at, ?2)) AS last_conn
                 FROM connections WHERE last_seen_at >= ?1 AND first_seen_at < ?2 GROUP BY application_id)
             SELECT a.id, a.display_name, a.exe_name, a.is_tunnel,
                    COALESCE(u.ms, 0), COALESCE(n.s, 0), COALESCE(n.r, 0), COALESCE(c.cnt, 0),
                    MAX(COALESCE(u.last_used, 0), COALESCE(c.last_conn, 0))
             FROM applications a
             LEFT JOIN u ON u.application_id = a.id
             LEFT JOIN n ON n.application_id = a.id
             LEFT JOIN c ON c.application_id = a.id
             WHERE u.application_id IS NOT NULL OR n.application_id IS NOT NULL OR c.application_id IS NOT NULL
             ORDER BY COALESCE(u.ms, 0) DESC, COALESCE(n.r, 0) + COALESCE(n.s, 0) DESC",
        )?;
        let rows = st.query_map(params![from, to], |r| {
            let last: i64 = r.get(8)?;
            Ok(AppSummary {
                application_id: r.get(0)?,
                display_name: r.get(1)?,
                exe_name: r.get(2)?,
                is_tunnel: r.get(3)?,
                active_ms: r.get(4)?,
                bytes_sent: r.get(5)?,
                bytes_recv: r.get(6)?,
                connections: r.get(7)?,
                last_activity_at: (last > 0).then_some(last),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn app_info(&self, app_id: i64) -> anyhow::Result<Option<AppInfo>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, display_name, exe_name, exe_path, publisher, is_tunnel, first_seen_at, last_seen_at
                 FROM applications WHERE id = ?1",
                [app_id],
                |r| {
                    Ok(AppInfo {
                        application_id: r.get(0)?,
                        display_name: r.get(1)?,
                        exe_name: r.get(2)?,
                        exe_path: r.get(3)?,
                        publisher: r.get(4)?,
                        is_tunnel: r.get(5)?,
                        first_seen_at: r.get(6)?,
                        last_seen_at: r.get(7)?,
                    })
                },
            )
            .optional()?)
    }

    /// Sessions overlapping the range (clipped), newest first.
    pub fn session_rows(
        &self,
        from: Millis,
        to: Millis,
        app_id: Option<i64>,
        limit: u32,
    ) -> anyhow::Result<Vec<SessionRow>> {
        let mut st = self.conn.prepare_cached(
            "SELECT a.id, a.display_name, s.pid, MAX(s.started_at, ?1), MIN(s.ended_at, ?2)
             FROM usage_sessions s JOIN applications a ON a.id = s.application_id
             WHERE s.started_at < ?2 AND s.ended_at > ?1 AND (?3 IS NULL OR s.application_id = ?3)
             ORDER BY s.started_at DESC LIMIT ?4",
        )?;
        let rows = st.query_map(params![from, to, app_id, limit], |r| {
            Ok(SessionRow {
                application_id: r.get(0)?,
                display_name: r.get(1)?,
                pid: r.get(2)?,
                started_at: r.get(3)?,
                ended_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Active time and bytes per bucket. Sessions are split across bucket
    /// boundaries; network minute/hour rows fall in the bucket of their start.
    /// VPN tunnel transport is excluded unless `app_id` names that app.
    pub fn series(&self, edges: &[Millis], app_id: Option<i64>) -> anyhow::Result<Vec<Bucket>> {
        check_edges(edges)?;
        let (from, to) = (edges[0], edges[edges.len() - 1]);
        let mut out: Vec<Bucket> = edges
            .windows(2)
            .map(|w| Bucket {
                start: w[0],
                end: w[1],
                active_ms: 0,
                bytes_sent: 0,
                bytes_recv: 0,
            })
            .collect();

        let mut st = self.conn.prepare_cached(
            "SELECT MAX(started_at, ?1), MIN(ended_at, ?2) FROM usage_sessions
             WHERE started_at < ?2 AND ended_at > ?1 AND (?3 IS NULL OR application_id = ?3)",
        )?;
        let mut rows = st.query(params![from, to, app_id])?;
        while let Some(r) = rows.next()? {
            let (mut s, e): (Millis, Millis) = (r.get(0)?, r.get(1)?);
            while s < e {
                let Some(i) = bucket_of(edges, s) else { break };
                let b = &mut out[i];
                let piece_end = e.min(b.end);
                b.active_ms += piece_end - s;
                s = piece_end;
            }
        }

        let mut st = self.conn.prepare_cached(
            "SELECT b.bucket_start, SUM(b.bytes_sent), SUM(b.bytes_recv) FROM (
                 SELECT application_id, bucket_start, bytes_sent, bytes_recv FROM network_minute WHERE bucket_start >= ?1 AND bucket_start < ?2
                 UNION ALL
                 SELECT application_id, bucket_start, bytes_sent, bytes_recv FROM network_hour WHERE bucket_start >= ?1 AND bucket_start < ?2) b
             JOIN applications a ON a.id = b.application_id
             WHERE (?3 IS NULL AND a.is_tunnel = 0) OR b.application_id = ?3
             GROUP BY b.bucket_start",
        )?;
        let mut rows = st.query(params![from, to, app_id])?;
        while let Some(r) = rows.next()? {
            if let Some(i) = bucket_of(edges, r.get(0)?) {
                out[i].bytes_sent += r.get::<_, i64>(1)?;
                out[i].bytes_recv += r.get::<_, i64>(2)?;
            }
        }
        Ok(out)
    }

    /// TCP vs UDP payload bytes (tunnel transport excluded).
    pub fn network_by_protocol(
        &self,
        from: Millis,
        to: Millis,
        app_id: Option<i64>,
    ) -> anyhow::Result<Vec<ProtocolTotal>> {
        let mut st = self.conn.prepare_cached(
            "SELECT b.protocol, SUM(b.bytes_sent), SUM(b.bytes_recv) FROM (
                 SELECT application_id, protocol, bytes_sent, bytes_recv FROM network_minute WHERE bucket_start >= ?1 AND bucket_start < ?2
                 UNION ALL
                 SELECT application_id, protocol, bytes_sent, bytes_recv FROM network_hour WHERE bucket_start >= ?1 AND bucket_start < ?2) b
             JOIN applications a ON a.id = b.application_id
             WHERE (?3 IS NULL AND a.is_tunnel = 0) OR b.application_id = ?3
             GROUP BY b.protocol ORDER BY b.protocol",
        )?;
        let rows = st.query_map(params![from, to, app_id], |r| {
            Ok(ProtocolTotal {
                protocol: if r.get::<_, i64>(0)? == 0 {
                    "tcp"
                } else {
                    "udp"
                },
                bytes_sent: r.get(1)?,
                bytes_recv: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bucket_lookup() {
        let e = [0, 10, 20];
        assert_eq!(bucket_of(&e, 0), Some(0));
        assert_eq!(bucket_of(&e, 10), Some(1));
        assert_eq!(bucket_of(&e, 19), Some(1));
        assert_eq!(bucket_of(&e, 20), None);
        assert_eq!(bucket_of(&e, -1), None);
    }

    #[test]
    fn edges_validated() {
        assert!(check_edges(&[0]).is_err());
        assert!(check_edges(&[0, 0]).is_err());
        assert!(check_edges(&[0, 5, 3]).is_err());
        assert!(check_edges(&[0, 5]).is_ok());
    }
}

/// Bytes of one network adapter over a range (adapter counters, no elevation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InterfaceTotal {
    pub iface_key: String,
    pub name: String,
    /// "physical" | "vpn"
    pub kind: String,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
}

/// Adapter bytes per bucket, physical and VPN kept apart (they overlap).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct InterfaceBucket {
    pub start: Millis,
    pub end: Millis,
    pub physical_sent: i64,
    pub physical_recv: i64,
    pub vpn_sent: i64,
    pub vpn_recv: i64,
}

impl Store {
    pub fn interface_totals(
        &self,
        from: Millis,
        to: Millis,
    ) -> anyhow::Result<Vec<InterfaceTotal>> {
        let mut st = self.conn.prepare_cached(
            "SELECT iface_key,
                    (SELECT name FROM interface_minute l WHERE l.iface_key = m.iface_key ORDER BY bucket_start DESC LIMIT 1),
                    kind, SUM(bytes_sent), SUM(bytes_recv)
             FROM interface_minute m WHERE bucket_start >= ?1 AND bucket_start < ?2
             GROUP BY iface_key, kind ORDER BY kind, SUM(bytes_recv) + SUM(bytes_sent) DESC",
        )?;
        let rows = st.query_map(params![from, to], |r| {
            Ok(InterfaceTotal {
                iface_key: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                bytes_sent: r.get(3)?,
                bytes_recv: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn interface_series(&self, edges: &[Millis]) -> anyhow::Result<Vec<InterfaceBucket>> {
        check_edges(edges)?;
        let (from, to) = (edges[0], edges[edges.len() - 1]);
        let mut out: Vec<InterfaceBucket> = edges
            .windows(2)
            .map(|w| InterfaceBucket {
                start: w[0],
                end: w[1],
                ..Default::default()
            })
            .collect();
        let mut st = self.conn.prepare_cached(
            "SELECT bucket_start, kind, SUM(bytes_sent), SUM(bytes_recv) FROM interface_minute
             WHERE bucket_start >= ?1 AND bucket_start < ?2 GROUP BY bucket_start, kind",
        )?;
        let mut rows = st.query(params![from, to])?;
        while let Some(r) = rows.next()? {
            if let Some(i) = bucket_of(edges, r.get(0)?) {
                let (s, v): (i64, i64) = (r.get(2)?, r.get(3)?);
                let b = &mut out[i];
                if r.get::<_, String>(1)? == "vpn" {
                    b.vpn_sent += s;
                    b.vpn_recv += v;
                } else {
                    b.physical_sent += s;
                    b.physical_recv += v;
                }
            }
        }
        Ok(out)
    }
}
