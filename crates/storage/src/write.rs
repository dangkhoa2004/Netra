//! Batched ingestion: one transaction per batch.

use std::collections::HashMap;

use rusqlite::Transaction;

use crate::{AppIdentity, Millis, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protocol {
    Tcp = 0,
    Udp = 1,
}

#[derive(Debug, Clone)]
pub struct SessionRecord {
    pub app: AppIdentity,
    pub pid: u32,
    pub started_at: Millis,
    pub ended_at: Millis,
}

/// Byte delta observed for an app since the previous batch.
#[derive(Debug, Clone)]
pub struct NetworkRecord {
    pub app: AppIdentity,
    pub at: Millis,
    pub protocol: Protocol,
    pub bytes_sent: u64,
    pub bytes_recv: u64,
}

#[derive(Debug, Clone)]
pub struct ConnectionRecord {
    pub app: AppIdentity,
    pub pid: u32,
    pub protocol: Protocol,
    pub local: (String, u16),
    pub remote: (String, u16),
    pub seen_at: Millis,
    pub state: u32,
}

#[derive(Debug, Clone)]
pub struct DnsRecord {
    pub app: Option<AppIdentity>,
    pub hostname: String,
    pub address: String,
    pub observed_at: Millis,
}

/// Byte delta of one network adapter since the previous sample.
#[derive(Debug, Clone)]
pub struct InterfaceRecord {
    pub key: String,
    pub name: String,
    /// "physical" or "vpn".
    pub kind: &'static str,
    pub at: Millis,
    pub bytes_sent: u64,
    pub bytes_recv: u64,
}

#[derive(Debug, Default, Clone)]
pub struct Batch {
    pub sessions: Vec<SessionRecord>,
    pub network: Vec<NetworkRecord>,
    pub connections: Vec<ConnectionRecord>,
    pub dns: Vec<DnsRecord>,
    pub interfaces: Vec<InterfaceRecord>,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.sessions.is_empty()
            && self.interfaces.is_empty()
            && self.network.is_empty()
            && self.connections.is_empty()
            && self.dns.is_empty()
    }

    /// Merges `other` into `self` (used when the writer is backed up).
    pub fn append(&mut self, mut other: Batch) {
        self.sessions.append(&mut other.sessions);
        self.network.append(&mut other.network);
        self.connections.append(&mut other.connections);
        self.dns.append(&mut other.dns);
        self.interfaces.append(&mut other.interfaces);
    }

    /// Drops the lowest-value records first (DNS, then connection refreshes)
    /// until at most `max` records remain; returns how many were dropped.
    /// Sessions and byte counts are never dropped.
    pub fn shed(&mut self, max: usize) -> usize {
        let before = self.len();
        while self.len() > max && !self.dns.is_empty() {
            let excess = (self.len() - max).min(self.dns.len());
            self.dns.drain(..excess);
        }
        while self.len() > max && !self.connections.is_empty() {
            let excess = (self.len() - max).min(self.connections.len());
            self.connections.drain(..excess);
        }
        before - self.len()
    }

    pub fn len(&self) -> usize {
        self.sessions.len()
            + self.interfaces.len()
            + self.network.len()
            + self.connections.len()
            + self.dns.len()
    }
}

/// A connection to an address this application had never been seen
/// contacting before (within retained history).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDestination {
    pub application_id: i64,
    pub display_name: String,
    pub remote_address: String,
    pub app_first_seen_at: Millis,
}

#[derive(Debug, Default, Clone)]
pub struct WriteOutcome {
    pub new_destinations: Vec<NewDestination>,
}

pub fn minute_bucket(at: Millis) -> Millis {
    at - at.rem_euclid(60_000)
}

fn upsert_apps(
    tx: &Transaction,
    batch: &Batch,
    now: Millis,
) -> anyhow::Result<HashMap<String, i64>> {
    let mut ids = HashMap::new();
    let mut st = tx.prepare_cached(
        "INSERT INTO applications(identity_key, exe_name, exe_path, display_name, is_tunnel, first_seen_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(identity_key) DO UPDATE SET last_seen_at = MAX(last_seen_at, excluded.last_seen_at),
                                                 is_tunnel = excluded.is_tunnel
         RETURNING id",
    )?;
    let all = batch
        .sessions
        .iter()
        .map(|s| &s.app)
        .chain(batch.network.iter().map(|n| &n.app))
        .chain(batch.connections.iter().map(|c| &c.app))
        .chain(batch.dns.iter().filter_map(|d| d.app.as_ref()));
    for app in all {
        if ids.contains_key(&app.identity_key) {
            continue;
        }
        let id: i64 = st.query_row(
            (
                &app.identity_key,
                &app.exe_name,
                &app.exe_path,
                &app.display_name,
                app.is_tunnel,
                now,
            ),
            |r| r.get(0),
        )?;
        ids.insert(app.identity_key.clone(), id);
    }
    Ok(ids)
}

impl Store {
    /// Commits a whole batch atomically. `now` stamps application last_seen.
    pub fn write(&mut self, batch: &Batch, now: Millis) -> anyhow::Result<WriteOutcome> {
        let mut outcome = WriteOutcome::default();
        if batch.is_empty() {
            return Ok(outcome);
        }
        let tx = self.conn.transaction()?;
        {
            let ids = upsert_apps(&tx, batch, now)?;
            let id = |a: &AppIdentity| ids[&a.identity_key];

            let mut st = tx.prepare_cached(
                // Last write wins: the final close may be *shorter* than an
                // earlier checkpoint (idle trimming), so no MAX() here.
                "INSERT INTO usage_sessions(application_id, pid, started_at, ended_at) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(application_id, pid, started_at) DO UPDATE SET ended_at = excluded.ended_at",
            )?;
            for s in &batch.sessions {
                st.execute((
                    id(&s.app),
                    s.pid,
                    s.started_at,
                    s.ended_at.max(s.started_at),
                ))?;
            }

            let mut st = tx.prepare_cached(
                "INSERT INTO network_minute(application_id, bucket_start, protocol, bytes_sent, bytes_recv)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT DO UPDATE SET bytes_sent = bytes_sent + excluded.bytes_sent,
                                           bytes_recv = bytes_recv + excluded.bytes_recv",
            )?;
            for n in batch
                .network
                .iter()
                .filter(|n| n.bytes_sent + n.bytes_recv > 0)
            {
                st.execute((
                    id(&n.app),
                    minute_bucket(n.at),
                    n.protocol as i64,
                    n.bytes_sent as i64,
                    n.bytes_recv as i64,
                ))?;
            }

            let mut st = tx.prepare_cached(
                "INSERT INTO connections(application_id, pid, protocol, local_address, local_port,
                                         remote_address, remote_port, first_seen_at, last_seen_at, state)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, ?9)
                 ON CONFLICT(pid, protocol, local_address, local_port, remote_address, remote_port)
                 DO UPDATE SET last_seen_at = MAX(last_seen_at, excluded.last_seen_at), state = excluded.state",
            )?;
            let mut seen_before = tx.prepare_cached(
                "SELECT EXISTS(SELECT 1 FROM connections WHERE application_id = ?1 AND remote_address = ?2)",
            )?;
            let mut app_meta = tx.prepare_cached(
                "SELECT display_name, first_seen_at FROM applications WHERE id = ?1",
            )?;
            let mut reported = std::collections::HashSet::new();
            for c in &batch.connections {
                let app_id = id(&c.app);
                if c.app.identity_key != AppIdentity::UNRESOLVED
                    && !reported.contains(&(app_id, c.remote.0.as_str()))
                    && !seen_before.query_row((app_id, &c.remote.0), |r| r.get::<_, bool>(0))?
                {
                    let (display_name, app_first_seen_at) =
                        app_meta.query_row([app_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
                    outcome.new_destinations.push(NewDestination {
                        application_id: app_id,
                        display_name,
                        remote_address: c.remote.0.clone(),
                        app_first_seen_at,
                    });
                    reported.insert((app_id, c.remote.0.as_str()));
                }
                st.execute((
                    id(&c.app),
                    c.pid,
                    c.protocol as i64,
                    &c.local.0,
                    c.local.1,
                    &c.remote.0,
                    c.remote.1,
                    c.seen_at,
                    c.state,
                ))?;
            }

            let mut st = tx.prepare_cached(
                "INSERT INTO dns_observations(application_id, hostname, address, source, observed_at)
                 VALUES (?1, ?2, ?3, 'dns_etw', ?4)",
            )?;
            for d in &batch.dns {
                st.execute((
                    d.app.as_ref().map(id),
                    &d.hostname,
                    &d.address,
                    d.observed_at,
                ))?;
            }
        }
        {
            let mut st = tx.prepare_cached(
                "INSERT INTO interface_minute(iface_key, bucket_start, name, kind, bytes_sent, bytes_recv)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT DO UPDATE SET bytes_sent = bytes_sent + excluded.bytes_sent,
                                           bytes_recv = bytes_recv + excluded.bytes_recv,
                                           name = excluded.name",
            )?;
            for i in batch
                .interfaces
                .iter()
                .filter(|i| i.bytes_sent + i.bytes_recv > 0)
            {
                st.execute((
                    &i.key,
                    minute_bucket(i.at),
                    &i.name,
                    i.kind,
                    i.bytes_sent as i64,
                    i.bytes_recv as i64,
                ))?;
            }
        }
        tx.commit()?;
        Ok(outcome)
    }
}
