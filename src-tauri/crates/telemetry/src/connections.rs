//! TCP/UDP endpoint tables with owning PID (IP Helper). Unelevated.
//!
//! These are *snapshots*: connections that open and close between two polls
//! are missed. Per-connection byte counts are NOT available from these tables.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Endpoint {
    pub protocol: Protocol,
    pub pid: u32,
    pub local: (IpAddr, u16),
    /// `None` for UDP (connectionless; the table has no remote side).
    pub remote: Option<(IpAddr, u16)>,
    /// MIB_TCP_STATE value for TCP; 0 for UDP.
    pub state: u32,
}

pub fn tcp_state_name(s: u32) -> &'static str {
    match s {
        1 => "CLOSED",
        2 => "LISTEN",
        3 => "SYN_SENT",
        4 => "SYN_RCVD",
        5 => "ESTABLISHED",
        6 => "FIN_WAIT1",
        7 => "FIN_WAIT2",
        8 => "CLOSE_WAIT",
        9 => "CLOSING",
        10 => "LAST_ACK",
        11 => "TIME_WAIT",
        12 => "DELETE_TCB",
        _ => "",
    }
}

fn port(p: u32) -> u16 {
    u16::from_be(p as u16)
}

fn v4(a: u32) -> IpAddr {
    IpAddr::V4(Ipv4Addr::from(a.to_ne_bytes()))
}

/// Calls an IP Helper "size then fill" API, growing the buffer on races.
fn fetch(
    mut call: impl FnMut(*mut core::ffi::c_void, &mut u32) -> u32,
) -> anyhow::Result<Vec<u64>> {
    let mut size = 0u32;
    let _ = call(std::ptr::null_mut(), &mut size);
    for _ in 0..5 {
        // u64 storage keeps the buffer 8-byte aligned for the row structs.
        let mut buf = vec![0u64; (size as usize).div_ceil(8) + 1];
        size = (buf.len() * 8) as u32;
        let rc = call(buf.as_mut_ptr().cast(), &mut size);
        if rc == NO_ERROR.0 {
            return Ok(buf);
        }
        if rc != ERROR_INSUFFICIENT_BUFFER.0 {
            anyhow::bail!("IP Helper call failed: {rc}");
        }
    }
    anyhow::bail!("IP Helper table kept growing")
}

/// # Safety
/// `buf` must hold a table laid out as `{ dwNumEntries: u32, table: [R; n] }`
/// as written by GetExtended{Tcp,Udp}Table for row type `R`.
unsafe fn rows<R>(buf: &[u64], table_offset: usize) -> &[R] {
    let base = buf.as_ptr().cast::<u8>();
    // SAFETY: guaranteed by caller.
    unsafe {
        let n = *base.cast::<u32>() as usize;
        std::slice::from_raw_parts(base.add(table_offset).cast::<R>(), n)
    }
}

pub fn snapshot() -> anyhow::Result<Vec<Endpoint>> {
    let mut out = Vec::new();

    // SAFETY (all four blocks): the buffer pointer/size pair comes from `fetch`
    // and is valid for writes of `size` bytes.
    let t4 = fetch(|p, s| unsafe {
        GetExtendedTcpTable(
            Some(p),
            s,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    })?;
    // SAFETY: buffer filled by GetExtendedTcpTable(AF_INET, OWNER_PID_ALL).
    for r in unsafe {
        rows::<MIB_TCPROW_OWNER_PID>(&t4, std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table))
    } {
        out.push(Endpoint {
            protocol: Protocol::Tcp,
            pid: r.dwOwningPid,
            local: (v4(r.dwLocalAddr), port(r.dwLocalPort)),
            remote: Some((v4(r.dwRemoteAddr), port(r.dwRemotePort))),
            state: r.dwState,
        });
    }

    let t6 = fetch(|p, s| unsafe {
        GetExtendedTcpTable(
            Some(p),
            s,
            false,
            AF_INET6.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    })?;
    // SAFETY: buffer filled by GetExtendedTcpTable(AF_INET6, OWNER_PID_ALL).
    for r in unsafe {
        rows::<MIB_TCP6ROW_OWNER_PID>(&t6, std::mem::offset_of!(MIB_TCP6TABLE_OWNER_PID, table))
    } {
        out.push(Endpoint {
            protocol: Protocol::Tcp,
            pid: r.dwOwningPid,
            local: (
                IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)),
                port(r.dwLocalPort),
            ),
            remote: Some((
                IpAddr::V6(Ipv6Addr::from(r.ucRemoteAddr)),
                port(r.dwRemotePort),
            )),
            state: r.dwState,
        });
    }

    let u4 = fetch(|p, s| unsafe {
        GetExtendedUdpTable(Some(p), s, false, AF_INET.0 as u32, UDP_TABLE_OWNER_PID, 0)
    })?;
    // SAFETY: buffer filled by GetExtendedUdpTable(AF_INET, OWNER_PID).
    for r in unsafe {
        rows::<MIB_UDPROW_OWNER_PID>(&u4, std::mem::offset_of!(MIB_UDPTABLE_OWNER_PID, table))
    } {
        out.push(Endpoint {
            protocol: Protocol::Udp,
            pid: r.dwOwningPid,
            local: (v4(r.dwLocalAddr), port(r.dwLocalPort)),
            remote: None,
            state: 0,
        });
    }

    let u6 = fetch(|p, s| unsafe {
        GetExtendedUdpTable(Some(p), s, false, AF_INET6.0 as u32, UDP_TABLE_OWNER_PID, 0)
    })?;
    // SAFETY: buffer filled by GetExtendedUdpTable(AF_INET6, OWNER_PID).
    for r in unsafe {
        rows::<MIB_UDP6ROW_OWNER_PID>(&u6, std::mem::offset_of!(MIB_UDP6TABLE_OWNER_PID, table))
    } {
        out.push(Endpoint {
            protocol: Protocol::Udp,
            pid: r.dwOwningPid,
            local: (
                IpAddr::V6(Ipv6Addr::from(r.ucLocalAddr)),
                port(r.dwLocalPort),
            ),
            remote: None,
            state: 0,
        });
    }

    Ok(out)
}

/// A remote endpoint worth showing: TCP, not listening, not loopback/unspecified.
pub fn is_remote(e: &Endpoint) -> bool {
    match e.remote {
        Some((ip, p)) => e.state != 2 && p != 0 && !ip.is_loopback() && !ip.is_unspecified(),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_is_network_order() {
        // 443 = 0x01BB, stored big-endian in the low word.
        assert_eq!(port(0xBB01), 443);
    }

    #[test]
    fn snapshot_observes_own_listener() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let snap = snapshot().unwrap();
        assert!(snap.iter().any(|e| e.protocol == Protocol::Tcp
            && e.pid == std::process::id()
            && e.local.1 == p
            && e.state == 2));
    }

    #[test]
    fn snapshot_observes_own_ipv6_and_udp() {
        let u = std::net::UdpSocket::bind("[::1]:0").unwrap();
        let p = u.local_addr().unwrap().port();
        let snap = snapshot().unwrap();
        assert!(snap.iter().any(|e| e.protocol == Protocol::Udp
            && e.pid == std::process::id()
            && e.local == (IpAddr::V6(Ipv6Addr::LOCALHOST), p)));
    }
}
