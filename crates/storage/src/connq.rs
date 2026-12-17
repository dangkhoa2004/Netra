//! Connection explorer and destination queries.
//!
//! Search semantics (all index-assisted, never a full-history scan in JS):
//! * digits only   -> remote port equals, or remote address starts with it
//! * otherwise     -> remote address prefix, hostname-evidence prefix
//!   (case-insensitive), or application name contains (applications is small)

use rusqlite::types::Value;
use serde::{Deserialize, Serialize};

use crate::{HostEvidence, Millis, Store};

pub const MAX_PAGE: u32 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IpFamily {
    V4,
    V6,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnSort {
    App,
    Remote,
    Port,
    FirstSeen,
    LastSeen,
    State,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ConnectionFilter {
    pub from: Millis,
    pub to: Millis,
    pub app_id: Option<i64>,
    /// 0 = TCP, 1 = UDP.
    pub protocol: Option<u8>,
    pub family: Option<IpFamily>,
    /// Only connections seen at or after this time ("currently open").
    pub seen_since: Option<Millis>,
    pub search: Option<String>,
    pub sort: ConnSort,
    pub desc: bool,
    pub limit: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectionRow {
    pub id: i64,
    pub application_id: i64,
    pub display_name: String,
    pub pid: u32,
    pub protocol: &'static str,
    pub local_address: String,
    pub local_port: u16,
    pub remote_address: String,
    pub remote_port: u16,
    pub first_seen_at: Millis,
    pub last_seen_at: Millis,
    pub state: u32,
    pub host: Option<HostEvidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConnectionPage {
    pub total: i64,
    pub rows: Vec<ConnectionRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Destination {
    pub remote_address: String,
    /// Distinct remote ports, ascending.
    pub ports: Vec<u16>,
    pub connections: i64,
    pub apps: i64,
    pub first_seen_at: Millis,
    pub last_seen_at: Millis,
    pub host: Option<HostEvidence>,
}

/// Host evidence for `addr_expr`, preferring an observation by `app_expr`.
fn host_subquery(addr_expr: &str, app_expr: &str) -> String {
    format!(
        "(SELECT hostname || char(31) || source || char(31) || (application_id IS {app_expr})
          FROM dns_observations WHERE address = {addr_expr}
          ORDER BY (application_id IS {app_expr}) DESC, observed_at DESC LIMIT 1)"
    )
}

fn parse_host(v: Option<String>) -> Option<HostEvidence> {
    let v = v?;
    let mut it = v.split('\u{1f}');
    Some(HostEvidence {
        hostname: it.next()?.to_string(),
        source: it.next()?.to_string(),
        same_app: it.next()? == "1",
    })
}

/// Upper bound for a prefix range scan: `col >= p AND col < p || U+10FFFF`.
fn prefix_end(p: &str) -> String {
    format!("{p}\u{10FFFF}")
}

impl Store {
    pub fn query_connections(&self, f: &ConnectionFilter) -> anyhow::Result<ConnectionPage> {
        anyhow::ensure!(f.from < f.to, "empty range");
        anyhow::ensure!(
            f.limit > 0 && f.limit <= MAX_PAGE,
            "limit must be 1..={MAX_PAGE}"
        );
        let mut wh = vec![
            "c.last_seen_at >= ?".to_string(),
            "c.first_seen_at < ?".to_string(),
        ];
        let mut p: Vec<Value> = vec![f.from.into(), f.to.into()];
        if let Some(a) = f.app_id {
            wh.push("c.application_id = ?".into());
            p.push(a.into());
        }
        if let Some(pr) = f.protocol {
            anyhow::ensure!(pr <= 1, "protocol must be 0 or 1");
            wh.push("c.protocol = ?".into());
            p.push(i64::from(pr).into());
        }
        match f.family {
            Some(IpFamily::V4) => wh.push("instr(c.remote_address, ':') = 0".into()),
            Some(IpFamily::V6) => wh.push("instr(c.remote_address, ':') > 0".into()),
            None => {}
        }
        if let Some(s) = f.seen_since {
            wh.push("c.last_seen_at >= ?".into());
            p.push(s.into());
        }
        if let Some(q) = f.search.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
            anyhow::ensure!(q.len() <= 200, "search text too long");
            let lower = q.to_lowercase();
            if q.chars().all(|c| c.is_ascii_digit()) && q.len() <= 5 {
                wh.push(
                    "(c.remote_port = ? OR (c.remote_address >= ? AND c.remote_address < ?))"
                        .into(),
                );
                p.push(q.parse::<i64>().unwrap_or(-1).into());
                p.push(q.to_string().into());
                p.push(prefix_end(q).into());
            } else {
                wh.push(
                    "((c.remote_address >= ? AND c.remote_address < ?)
                      OR EXISTS (SELECT 1 FROM dns_observations d WHERE d.address = c.remote_address
                                 AND d.hostname >= ? AND d.hostname < ?)
                      OR a.display_name LIKE ? ESCAPE '\\')"
                        .into(),
                );
                p.push(lower.clone().into());
                p.push(prefix_end(&lower).into());
                p.push(lower.clone().into());
                p.push(prefix_end(&lower).into());
                let like = lower
                    .replace('\\', "\\\\")
                    .replace('%', "\\%")
                    .replace('_', "\\_");
                p.push(format!("%{like}%").into());
            }
        }
        let where_sql = wh.join(" AND ");
        let total: i64 = self.conn.query_row(
            &format!("SELECT COUNT(*) FROM connections c JOIN applications a ON a.id = c.application_id WHERE {where_sql}"),
            rusqlite::params_from_iter(p.iter()),
            |r| r.get(0),
        )?;
        // Sort column comes from a closed enum, never from user text.
        let order = match f.sort {
            ConnSort::App => "a.display_name",
            ConnSort::Remote => "c.remote_address",
            ConnSort::Port => "c.remote_port",
            ConnSort::FirstSeen => "c.first_seen_at",
            ConnSort::LastSeen => "c.last_seen_at",
            ConnSort::State => "c.state",
        };
        let dir = if f.desc { "DESC" } else { "ASC" };
        let sql = format!(
            "SELECT c.id, c.application_id, a.display_name, c.pid, c.protocol, c.local_address, c.local_port,
                    c.remote_address, c.remote_port, c.first_seen_at, c.last_seen_at, c.state,
                    {host}
             FROM connections c JOIN applications a ON a.id = c.application_id
             WHERE {where_sql}
             ORDER BY {order} {dir}, c.id {dir} LIMIT ? OFFSET ?",
            host = host_subquery("c.remote_address", "c.application_id"),
        );
        p.push(i64::from(f.limit).into());
        p.push(i64::from(f.offset).into());
        let mut st = self.conn.prepare(&sql)?;
        let rows = st.query_map(rusqlite::params_from_iter(p.iter()), |r| {
            Ok(ConnectionRow {
                id: r.get(0)?,
                application_id: r.get(1)?,
                display_name: r.get(2)?,
                pid: r.get(3)?,
                protocol: if r.get::<_, i64>(4)? == 0 {
                    "tcp"
                } else {
                    "udp"
                },
                local_address: r.get(5)?,
                local_port: r.get(6)?,
                remote_address: r.get(7)?,
                remote_port: r.get(8)?,
                first_seen_at: r.get(9)?,
                last_seen_at: r.get(10)?,
                state: r.get(11)?,
                host: parse_host(r.get(12)?),
            })
        })?;
        Ok(ConnectionPage {
            total,
            rows: rows.collect::<Result<_, _>>()?,
        })
    }

    /// Remote addresses ranked by number of observed connections. Note: no
    /// per-destination byte counts exist (see KNOWN_LIMITATIONS.md).
    pub fn destinations(
        &self,
        from: Millis,
        to: Millis,
        app_id: Option<i64>,
        limit: u32,
    ) -> anyhow::Result<Vec<Destination>> {
        let sql = format!(
            "SELECT c.remote_address, GROUP_CONCAT(DISTINCT c.remote_port), COUNT(*), COUNT(DISTINCT c.application_id),
                    MIN(c.first_seen_at), MAX(c.last_seen_at), {host}
             FROM connections c
             WHERE c.last_seen_at >= ?1 AND c.first_seen_at < ?2 AND (?3 IS NULL OR c.application_id = ?3)
             GROUP BY c.remote_address ORDER BY COUNT(*) DESC, MAX(c.last_seen_at) DESC LIMIT ?4",
            host = host_subquery("c.remote_address", "?3"),
        );
        let mut st = self.conn.prepare_cached(&sql)?;
        let rows = st.query_map(
            rusqlite::params![from, to, app_id, limit.min(MAX_PAGE)],
            |r| {
                let ports: String = r.get::<_, Option<String>>(1)?.unwrap_or_default();
                let mut ports: Vec<u16> = ports.split(',').filter_map(|s| s.parse().ok()).collect();
                ports.sort_unstable();
                Ok(Destination {
                    remote_address: r.get(0)?,
                    ports,
                    connections: r.get(2)?,
                    apps: r.get(3)?,
                    first_seen_at: r.get(4)?,
                    last_seen_at: r.get(5)?,
                    host: parse_host(r.get(6)?),
                })
            },
        )?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}
