//! In-memory connection tracking between snapshots.
//!
//! * Emits a record when a connection is first seen, when its state changes,
//!   every 30 s while alive (last_seen refresh) and once when it disappears,
//!   instead of rewriting every row on every 2 s poll.
//! * Keys on (protocol, local, remote) without the PID, so a socket that
//!   enters TIME_WAIT (where Windows reports PID 0) keeps its earlier owner.

use std::collections::{HashMap, HashSet};
use std::net::IpAddr;

use netra_storage::{AppIdentity, ConnectionRecord, Protocol};
use netra_telemetry::connections::{Endpoint, Protocol as TProto, is_remote};

use crate::Millis;

const REFRESH_MS: Millis = 30_000;

type Key = (TProto, (IpAddr, u16), (IpAddr, u16));

struct Tracked {
    pid: u32,
    app: AppIdentity,
    state: u32,
    last_seen: Millis,
    persisted_at: Millis,
}

#[derive(Default)]
pub struct ConnTracker {
    live: HashMap<Key, Tracked>,
}

impl ConnTracker {
    pub fn active(&self) -> usize {
        self.live.len()
    }

    pub fn update(
        &mut self,
        snap: &[Endpoint],
        now: Millis,
        mut resolve: impl FnMut(u32) -> AppIdentity,
    ) -> Vec<ConnectionRecord> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for e in snap.iter().filter(|e| is_remote(e)) {
            let Some(remote) = e.remote else { continue };
            let key = (e.protocol, e.local, remote);
            seen.insert(key);
            match self.live.get_mut(&key) {
                Some(t) => {
                    let owner_changed = e.pid != 0 && e.pid != t.pid;
                    if owner_changed {
                        t.pid = e.pid;
                        t.app = resolve(e.pid);
                    }
                    let state_changed = t.state != e.state;
                    t.state = e.state;
                    t.last_seen = now;
                    if owner_changed || state_changed || now - t.persisted_at >= REFRESH_MS {
                        t.persisted_at = now;
                        out.push(record(&key, t));
                    }
                }
                None => {
                    let app = if e.pid == 0 {
                        AppIdentity::unresolved()
                    } else {
                        resolve(e.pid)
                    };
                    let t = Tracked {
                        pid: e.pid,
                        app,
                        state: e.state,
                        last_seen: now,
                        persisted_at: now,
                    };
                    out.push(record(&key, &t));
                    self.live.insert(key, t);
                }
            }
        }
        self.live.retain(|k, t| {
            if seen.contains(k) {
                return true;
            }
            if t.last_seen > t.persisted_at {
                out.push(record(k, t));
            }
            false
        });
        out
    }
}

fn record(k: &Key, t: &Tracked) -> ConnectionRecord {
    ConnectionRecord {
        app: t.app.clone(),
        pid: t.pid,
        protocol: if k.0 == TProto::Tcp {
            Protocol::Tcp
        } else {
            Protocol::Udp
        },
        local: (k.1.0.to_string(), k.1.1),
        remote: (k.2.0.to_string(), k.2.1),
        seen_at: t.last_seen,
        state: t.state,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(pid: u32, lport: u16, state: u32) -> Endpoint {
        Endpoint {
            protocol: TProto::Tcp,
            pid,
            local: ("10.0.0.2".parse().unwrap(), lport),
            remote: Some(("1.1.1.1".parse().unwrap(), 443)),
            state,
        }
    }

    fn app(pid: u32) -> AppIdentity {
        AppIdentity::from_image_path(Some(&format!(r"C:\app{pid}.exe")), false)
    }

    #[test]
    fn emits_new_then_only_refreshes() {
        let mut t = ConnTracker::default();
        assert_eq!(t.update(&[ep(7, 1, 5)], 0, app).len(), 1);
        assert_eq!(t.update(&[ep(7, 1, 5)], 2_000, app).len(), 0);
        assert_eq!(t.update(&[ep(7, 1, 5)], 30_000, app).len(), 1);
    }

    #[test]
    fn time_wait_keeps_owner() {
        let mut t = ConnTracker::default();
        t.update(&[ep(7, 1, 5)], 0, app);
        let r = t.update(&[ep(0, 1, 11)], 2_000, app);
        assert_eq!(
            (r[0].pid, r[0].state, r[0].app.identity_key.as_str()),
            (7, 11, r"c:\app7.exe")
        );
    }

    #[test]
    fn disappearance_flushes_last_seen() {
        let mut t = ConnTracker::default();
        t.update(&[ep(7, 1, 5)], 0, app);
        t.update(&[ep(7, 1, 5)], 2_000, app); // not persisted
        let r = t.update(&[], 4_000, app);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].seen_at, 2_000);
        assert_eq!(t.active(), 0);
    }

    #[test]
    fn pid_zero_new_is_unresolved() {
        let mut t = ConnTracker::default();
        let r = t.update(&[ep(0, 9, 11)], 0, app);
        assert_eq!(r[0].app.identity_key, "unresolved");
    }
}
