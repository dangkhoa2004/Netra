//! Per-adapter traffic meter (GetIfTable2 counters; no elevation needed).
//!
//! Physical adapters carry everything (VPN traffic included, encrypted); VPN
//! adapters carry the traffic routed through the tunnel. They are reported
//! side by side and never summed.

use std::collections::HashMap;
use std::time::Instant;

use netra_storage::InterfaceRecord;
use netra_telemetry::interfaces::{IfKind, Iface, counter_delta};
use serde::Serialize;

use crate::Millis;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IfaceRate {
    pub key: String,
    pub name: String,
    pub kind: &'static str,
    pub down_bps: u64,
    pub up_bps: u64,
}

fn kind_str(k: IfKind) -> &'static str {
    match k {
        IfKind::Physical => "physical",
        IfKind::Vpn => "vpn",
    }
}

#[derive(Default)]
pub struct IfaceMeter {
    prev: HashMap<u64, (u64, u64)>,
    last: Option<Instant>,
    open: HashMap<u64, InterfaceRecord>,
    done: Vec<InterfaceRecord>,
    pub live: Vec<IfaceRate>,
}

impl IfaceMeter {
    /// Feed one counter snapshot. `record` = false (paused / network monitoring
    /// off) still advances the counters but stores nothing.
    pub fn sample(&mut self, ifaces: &[Iface], now: Millis, record: bool) {
        let elapsed = self
            .last
            .map(|t| t.elapsed().as_secs_f64())
            .unwrap_or(0.0)
            .max(0.001);
        let first = self.last.is_none();
        self.last = Some(Instant::now());
        let mut live = Vec::new();
        let mut seen = HashMap::new();
        for i in ifaces {
            let cur = (i.in_octets, i.out_octets);
            seen.insert(i.luid, cur);
            let Some(&(pin, pout)) = self.prev.get(&i.luid) else {
                continue;
            };
            if first {
                continue;
            }
            let (din, dout) = (counter_delta(pin, cur.0), counter_delta(pout, cur.1));
            let key = i.luid.to_string();
            live.push(IfaceRate {
                key: key.clone(),
                name: i.alias.clone(),
                kind: kind_str(i.kind),
                down_bps: (din as f64 / elapsed) as u64,
                up_bps: (dout as f64 / elapsed) as u64,
            });
            if !record || din + dout == 0 {
                continue;
            }
            let rec = self.open.entry(i.luid).or_insert_with(|| InterfaceRecord {
                key: key.clone(),
                name: i.alias.clone(),
                kind: kind_str(i.kind),
                at: now,
                bytes_sent: 0,
                bytes_recv: 0,
            });
            // Never let one record span two minute buckets.
            if rec.at / 60_000 != now / 60_000 {
                let fresh = InterfaceRecord {
                    at: now,
                    bytes_sent: 0,
                    bytes_recv: 0,
                    ..rec.clone()
                };
                self.done.push(std::mem::replace(rec, fresh));
            }
            rec.bytes_sent += dout;
            rec.bytes_recv += din;
        }
        self.prev = seen;
        live.sort_by_key(|r| {
            (
                r.kind != "physical",
                std::cmp::Reverse(r.down_bps + r.up_bps),
            )
        });
        self.live = if record { live } else { Vec::new() };
    }

    /// Records ready to be written (closed minutes plus the open ones).
    pub fn drain(&mut self) -> Vec<InterfaceRecord> {
        let mut out = std::mem::take(&mut self.done);
        out.extend(self.open.drain().map(|(_, r)| r));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(luid: u64, kind: IfKind, rx: u64, tx: u64) -> Iface {
        Iface {
            luid,
            alias: format!("if{luid}"),
            description: String::new(),
            kind,
            in_octets: rx,
            out_octets: tx,
        }
    }

    #[test]
    fn deltas_split_by_minute_and_kind() {
        let mut m = IfaceMeter::default();
        m.sample(
            &[
                iface(1, IfKind::Physical, 1000, 100),
                iface(2, IfKind::Vpn, 500, 50),
            ],
            0,
            true,
        );
        assert!(m.live.is_empty(), "first sample only primes the counters");
        m.sample(
            &[
                iface(1, IfKind::Physical, 1600, 160),
                iface(2, IfKind::Vpn, 800, 70),
            ],
            1_000,
            true,
        );
        assert_eq!(m.live.len(), 2);
        assert_eq!(m.live[0].kind, "physical");
        m.sample(
            &[
                iface(1, IfKind::Physical, 1700, 170),
                iface(2, IfKind::Vpn, 800, 70),
            ],
            61_000,
            true,
        );
        let mut recs = m.drain();
        recs.sort_by_key(|r| (r.key.clone(), r.at));
        let eth: Vec<_> = recs
            .iter()
            .filter(|r| r.key == "1")
            .map(|r| (r.at, r.bytes_recv, r.bytes_sent))
            .collect();
        assert_eq!(eth, vec![(1_000, 600, 60), (61_000, 100, 10)]);
        assert_eq!(
            recs.iter()
                .find(|r| r.key == "2")
                .map(|r| (r.kind, r.bytes_recv)),
            Some(("vpn", 300))
        );
    }

    #[test]
    fn counter_reset_and_paused() {
        let mut m = IfaceMeter::default();
        m.sample(&[iface(1, IfKind::Physical, 5000, 5000)], 0, true);
        m.sample(&[iface(1, IfKind::Physical, 40, 10)], 1_000, false); // adapter reset, paused
        assert!(m.drain().is_empty());
        assert!(m.live.is_empty());
        m.sample(&[iface(1, IfKind::Physical, 140, 20)], 2_000, true);
        assert_eq!(m.drain()[0].bytes_recv, 100);
    }
}
