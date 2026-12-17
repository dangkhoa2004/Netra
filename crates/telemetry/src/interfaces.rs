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
    fn totals_works_unelevated() {
        totals().expect("GetIfTable2 should succeed without elevation");
    }
}
