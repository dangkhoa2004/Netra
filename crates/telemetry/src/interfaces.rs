//! System-wide interface byte counters (GetIfTable2). Works unelevated; this
//! is the fallback "total traffic" source when per-process ETW is unavailable.

use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IfTotals {
    pub in_octets: u64,
    pub out_octets: u64,
    /// Descriptions of up+connected virtual tunnel-like interfaces (VPN,
    /// WireGuard/wintun, PPP). Non-empty => attribution accuracy is reduced.
    pub tunnels: Vec<String>,
}

const IF_TYPE_TUNNEL: u32 = 131;
const IF_TYPE_PPP: u32 = 23;
/// IF_TYPE_PROP_VIRTUAL: used by wintun (Cloudflare WARP, WireGuard), TAP.
const IF_TYPE_PROP_VIRTUAL: u32 = 53;

/// Tunnel heuristic, validated against Cloudflare WARP (wintun, type 53).
/// Down WAN miniports (also virtual) are excluded by the oper/media checks.
pub fn is_tunnel(if_type: u32, hardware: bool, oper_up: bool, media_connected: bool) -> bool {
    !hardware
        && oper_up
        && media_connected
        && matches!(if_type, IF_TYPE_TUNNEL | IF_TYPE_PPP | IF_TYPE_PROP_VIRTUAL)
}

pub fn totals() -> anyhow::Result<IfTotals> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: GetIfTable2 allocates the table; freed with FreeMibTable below.
    unsafe { GetIfTable2(&mut table) }.ok()?;
    let mut t = IfTotals::default();
    // SAFETY: table is non-null after success; rows has NumEntries elements.
    unsafe {
        let n = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts(
            std::ptr::addr_of!((*table).Table)
                .cast::<windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2>(),
            n,
        );
        for r in rows {
            // Only hardware-backed interfaces, to avoid counting the same bytes
            // on filter/virtual layers multiple times.
            let hw = r.InterfaceAndOperStatusFlags._bitfield & 0x1 != 0;
            if r.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                continue;
            }
            if is_tunnel(r.Type, hw, r.OperStatus.0 == 1, r.MediaConnectState.0 == 1) {
                let d = &r.Description;
                let len = d.iter().position(|&c| c == 0).unwrap_or(d.len());
                t.tunnels.push(String::from_utf16_lossy(&d[..len]));
            }
            if hw {
                t.in_octets += r.InOctets;
                t.out_octets += r.OutOctets;
            }
        }
        FreeMibTable(table.cast());
    }
    Ok(t)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IfKind {
    /// A real adapter (Ethernet, Wi-Fi): carries all traffic, VPN included (encrypted).
    Physical,
    /// A VPN/tunnel adapter: carries the traffic routed through the VPN (inner).
    Vpn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Iface {
    /// Stable per boot/adapter (NET_LUID).
    pub luid: u64,
    /// Friendly name, e.g. "Ethernet", "CloudflareWARP".
    pub alias: String,
    pub description: String,
    pub kind: IfKind,
    pub in_octets: u64,
    pub out_octets: u64,
}

fn wstr(w: &[u16]) -> String {
    let len = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..len])
}

/// Classifies a row: up physical adapters (not filter layers, which repeat the
/// same bytes) and up VPN tunnels. Everything else is ignored.
pub fn classify(
    if_type: u32,
    hardware: bool,
    filter: bool,
    oper_up: bool,
    media_connected: bool,
) -> Option<IfKind> {
    if if_type == IF_TYPE_SOFTWARE_LOOPBACK {
        return None;
    }
    if is_tunnel(if_type, hardware, oper_up, media_connected) {
        return Some(IfKind::Vpn);
    }
    (hardware && !filter && oper_up && media_connected).then_some(IfKind::Physical)
}

/// Active physical and VPN interfaces with their byte counters (unelevated).
pub fn list() -> anyhow::Result<Vec<Iface>> {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // SAFETY: GetIfTable2 allocates the table; freed with FreeMibTable below.
    unsafe { GetIfTable2(&mut table) }.ok()?;
    let mut out = Vec::new();
    // SAFETY: table is non-null after success; rows has NumEntries elements.
    unsafe {
        let n = (*table).NumEntries as usize;
        let rows = std::slice::from_raw_parts(
            std::ptr::addr_of!((*table).Table)
                .cast::<windows::Win32::NetworkManagement::IpHelper::MIB_IF_ROW2>(),
            n,
        );
        for r in rows {
            let flags = r.InterfaceAndOperStatusFlags._bitfield;
            let Some(kind) = classify(
                r.Type,
                flags & 0x1 != 0,
                flags & 0x2 != 0,
                r.OperStatus.0 == 1,
                r.MediaConnectState.0 == 1,
            ) else {
                continue;
            };
            out.push(Iface {
                luid: r.InterfaceLuid.Value,
                alias: wstr(&r.Alias),
                description: wstr(&r.Description),
                kind,
                in_octets: r.InOctets,
                out_octets: r.OutOctets,
            });
        }
        FreeMibTable(table.cast());
    }
    Ok(out)
}

/// Counter delta that treats a decrease (adapter reset/replug) as a restart
/// from zero rather than a huge wrapped value.
pub fn counter_delta(prev: u64, now: u64) -> u64 {
    if now >= prev { now - prev } else { now }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_handles_reset() {
        assert_eq!(counter_delta(100, 150), 50);
        assert_eq!(counter_delta(1_000, 20), 20);
    }

    #[test]
    fn tunnel_rule() {
        assert!(is_tunnel(53, false, true, true)); // wintun (WARP)
        assert!(!is_tunnel(53, false, false, false)); // down WAN miniport
        assert!(!is_tunnel(6, true, true, true)); // physical ethernet
        assert!(is_tunnel(131, false, true, true));
    }

    #[test]
    fn classify_rows() {
        assert_eq!(classify(6, true, false, true, true), Some(IfKind::Physical)); // Ethernet
        assert_eq!(classify(6, true, true, true, true), None); // filter layer on the same NIC
        assert_eq!(classify(53, false, false, true, true), Some(IfKind::Vpn)); // WARP (wintun)
        assert_eq!(classify(6, true, false, false, false), None); // unplugged
        assert_eq!(classify(24, false, false, true, true), None); // loopback
    }

    #[test]
    fn list_works_unelevated_and_finds_a_physical_adapter() {
        let v = list().expect("GetIfTable2 should succeed without elevation");
        assert!(
            v.iter().any(|i| i.kind == IfKind::Physical),
            "expected at least one connected physical adapter: {v:?}"
        );
    }

    #[test]
    fn totals_works_unelevated() {
        totals().expect("GetIfTable2 should succeed without elevation");
    }
}
