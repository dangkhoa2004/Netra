//! ETW real-time session for per-process byte counts and DNS evidence.
//!
//! Providers:
//! * Microsoft-Windows-Kernel-Network {7DD42A49-5329-4832-8DFD-43D979153A88}
//!   TCP/UDP send/recv events carrying PID + payload size.
//! * Microsoft-Windows-DNS-Client {1C95126E-7EEA-49A9-A3FE-A378B03DDB4D}
//!   event 3008 (query completed): name + resolved addresses + caller PID.
//!
//! Starting an ETW session requires Administrators or Performance Log Users.
//! When it fails, callers must surface "permission required"/degraded mode.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use ferrisetw::EventRecord;
use ferrisetw::parser::Parser;
use ferrisetw::provider::Provider;
use ferrisetw::schema_locator::SchemaLocator;
use ferrisetw::trace::UserTrace;

const KERNEL_NETWORK: &str = "7DD42A49-5329-4832-8DFD-43D979153A88";
const DNS_CLIENT: &str = "1C95126E-7EEA-49A9-A3FE-A378B03DDB4D";
pub const SESSION_NAME: &str = "Netra-Telemetry";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ByteCounts {
    pub tcp_sent: u64,
    pub tcp_recv: u64,
    pub udp_sent: u64,
    pub udp_recv: u64,
}

impl ByteCounts {
    pub fn sent(&self) -> u64 {
        self.tcp_sent + self.udp_sent
    }
    pub fn recv(&self) -> u64 {
        self.tcp_recv + self.udp_recv
    }
}

#[derive(Debug, Clone)]
pub struct DnsObservation {
    pub pid: u32,
    pub name: String,
    pub addresses: Vec<std::net::IpAddr>,
}

#[derive(Default)]
pub struct EtwState {
    pub bytes: HashMap<u32, ByteCounts>,
    pub dns: Vec<DnsObservation>,
    pub events: u64,
}

/// Which counter a Kernel-Network event id feeds.
/// Ids from the provider manifest: 10/11 TCPv4 send/recv, 26/27 TCPv6,
/// 42/43 UDPv4, 58/59 UDPv6. Retransmits (12/28) are intentionally ignored.
pub fn classify(event_id: u16) -> Option<fn(&mut ByteCounts) -> &mut u64> {
    match event_id {
        10 | 26 => Some(|b| &mut b.tcp_sent),
        11 | 27 => Some(|b| &mut b.tcp_recv),
        42 | 58 => Some(|b| &mut b.udp_sent),
        43 | 59 => Some(|b| &mut b.udp_recv),
        _ => None,
    }
}

/// Processes that carry *other* applications' traffic (VPN/tunnel clients).
/// Their ETW bytes are encapsulated copies of app traffic already counted per
/// app, so they are reported as "tunnel transport" and excluded from app
/// totals. Validated: warp-svc.exe ~= system-wide physical bytes while apps
/// behind it were also attributed (2026-12-17 elevated run).
pub fn is_tunnel_transport(exe_name: &str) -> bool {
    matches!(
        exe_name.to_ascii_lowercase().as_str(),
        "warp-svc.exe"
            | "openvpn.exe"
            | "wireguard.exe"
            | "tailscaled.exe"
            | "nordvpn-service.exe"
            | "expressvpnd.exe"
            | "protonvpn.wireguardservice.exe"
            | "mullvad-daemon.exe"
            | "zerotier-one_x64.exe"
    )
}

pub fn parse_dns_results(s: &str) -> Vec<std::net::IpAddr> {
    s.split(';')
        .filter_map(|p| {
            let p = p.trim();
            p.strip_prefix("::ffff:").unwrap_or(p).parse().ok()
        })
        .collect()
}

pub struct EtwSession {
    _trace: UserTrace,
    pub state: Arc<Mutex<EtwState>>,
}

pub fn start() -> anyhow::Result<EtwSession> {
    let state = Arc::new(Mutex::new(EtwState::default()));

    let s1 = state.clone();
    let net = Provider::by_guid(KERNEL_NETWORK)
        .add_callback(move |rec: &EventRecord, loc: &SchemaLocator| {
            let Some(field) = classify(rec.event_id()) else {
                return;
            };
            let Ok(schema) = loc.event_schema(rec) else {
                return;
            };
            let p = Parser::create(rec, &schema);
            let (Ok(pid), Ok(size)) = (p.try_parse::<u32>("PID"), p.try_parse::<u32>("size"))
            else {
                return;
            };
            if let Ok(mut st) = s1.lock() {
                st.events += 1;
                *field(st.bytes.entry(pid).or_default()) += size as u64;
            }
        })
        .build();

    let s2 = state.clone();
    let dns = Provider::by_guid(DNS_CLIENT)
        .add_callback(move |rec: &EventRecord, loc: &SchemaLocator| {
            if rec.event_id() != 3008 {
                return;
            }
            let Ok(schema) = loc.event_schema(rec) else {
                return;
            };
            let p = Parser::create(rec, &schema);
            let Ok(name) = p.try_parse::<String>("QueryName") else {
                return;
            };
            let results = p.try_parse::<String>("QueryResults").unwrap_or_default();
            let addresses = parse_dns_results(&results);
            if addresses.is_empty() {
                return;
            }
            if let Ok(mut st) = s2.lock() {
                st.dns.push(DnsObservation {
                    pid: rec.process_id(),
                    name,
                    addresses,
                });
                // PoC bound; the production pipeline drains into SQLite.
                if st.dns.len() > 10_000 {
                    st.dns.drain(..5_000);
                }
            }
        })
        .build();

    // Stop a stale session left by a crashed run (same name) before starting.
    let _ = ferrisetw::trace::stop_trace_by_name(SESSION_NAME);

    let trace = UserTrace::new()
        .named(SESSION_NAME.to_string())
        .enable(net)
        .enable(dns)
        .start_and_process()
        .map_err(|e| anyhow::anyhow!("ETW session failed to start: {e:?}"))?;
    Ok(EtwSession {
        _trace: trace,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_ids() {
        let mut b = ByteCounts::default();
        *classify(10).unwrap()(&mut b) += 5;
        *classify(59).unwrap()(&mut b) += 7;
        assert_eq!((b.tcp_sent, b.udp_recv, b.sent(), b.recv()), (5, 7, 5, 7));
        assert!(classify(12).is_none());
    }

    #[test]
    fn tunnel_transport_case_insensitive() {
        assert!(is_tunnel_transport("WARP-SVC.exe"));
        assert!(!is_tunnel_transport("chrome.exe"));
    }

    #[test]
    fn dns_results_parse() {
        let v =
            parse_dns_results("142.250.1.1;::ffff:10.0.0.1;2001:db8::1;type:  5 cname.example;");
        assert_eq!(v.len(), 3);
        assert_eq!(v[1].to_string(), "10.0.0.1");
    }
}
