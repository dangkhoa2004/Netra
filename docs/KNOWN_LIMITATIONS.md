# Known Limitations

Measured or observed on Windows 11 Pro 10.0.26300 unless noted.

## Telemetry
- **Per-app bytes and DNS evidence need ETW permission** (Administrators; Performance Log Users untested). Without it Netra records usage and connections only and says "Permission required" / "Not measured" — it never shows 0 B as if measured.
- **Connection list is a 2 s snapshot**: connections that open and close between polls are missed (observed with `curl`). Byte totals (ETW) are not affected.
- **No per-connection byte counts** (would need TCP ESTATS, admin + TCP only). Not shown, not estimated.
- **UDP/QUIC destinations are not visible** in connection tables (no remote side). HTTP/3 traffic is counted in bytes (ETW) but its endpoints are not listed.
- **Service processes** may be "Unresolved process" when Netra runs unelevated.
- **VPN/tunnels**: remote addresses may be the tunnel endpoint. Known VPN clients' traffic is labeled "tunnel transport" and excluded from totals (WARP validated; other clients by name list only).
- **DNS evidence** misses DNS-over-HTTPS done inside browsers. Observed DNS proves a lookup, not a visit.
- **Payload bytes** exclude IP/TCP headers, so totals run slightly below adapter counters.

## Usage time
- Idle detection uses last-input time: watching video without input ends the session after the idle threshold (default 5 min). Configurable.
- Modern Standby may not send a suspend event; idle and lock handling cover it.
- Lock, sleep/resume and logoff handling is implemented and unit-tested but **not yet verified live**.

## Storage / UI
- Applications are grouped by executable path; two different programs with the same file name (e.g. Claude desktop and Claude CLI, both `claude.exe`) appear as two rows with the same name until publisher/product names are read.
- Destinations are ranked by connection count; bytes per destination are not measured.
- Connection search is prefix-based for IPs and hostnames (index-assisted); app names match anywhere. The explorer loads at most 1,000 rows at a time — refine filters for more.
- Activity session history shows the latest 2,000 sessions of the range.
- Hour-level network buckets older than 30 days count wholly toward the range they start in.
- Daily chart buckets align to local midnight of the range start; a DST change inside a multi-day range shifts later buckets by one hour.
- Overview has no "previous period" comparison yet.
- Frontend lint uses oxlint instead of ESLint: typescript-eslint does not support TypeScript 7 yet (peer range < 6.1).
