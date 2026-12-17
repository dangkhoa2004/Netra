# Windows Telemetry

The PoC binary `netra-poc` has since become `netra-collector` (Phase 3).

Status legend: **VALIDATED** = observed on the dev machine (Windows 11 Pro 10.0.26300; unelevated run + one elevated 30 s run on 2026-12-17) by running `netra-poc` and/or tests. **NOT YET VALIDATED** = implemented but not observed.

## Summary

| Capability | API | Privilege | Status |
|---|---|---|---|
| Foreground app | `GetForegroundWindow` → `GetWindowThreadProcessId` → `QueryFullProcessImageNameW` | user | VALIDATED (incl. fullscreen game) |
| Idle | `GetLastInputInfo` + `GetTickCount` (wrap-safe) | user | VALIDATED (reports 0 s during active input) |
| TCP endpoints + PID (v4/v6) | `GetExtendedTcpTable(TCP_TABLE_OWNER_PID_ALL)` | user | VALIDATED (22 IPv4 / 46 IPv6 remote endpoints in 14 s) |
| UDP sockets + PID (v4/v6) | `GetExtendedUdpTable(UDP_TABLE_OWNER_PID)` | user | VALIDATED (local side only) |
| System-wide bytes | `GetIfTable2` (hardware interfaces, deltas) | user | VALIDATED |
| Per-process bytes (TCP/UDP, v4/v6) | ETW `Microsoft-Windows-Kernel-Network` events 10/11/26/27 (TCP) 42/43/58/59 (UDP), fields `PID`, `size` | Administrators (Performance Log Users untested) | **VALIDATED elevated** — 17,214 events/30 s; cs2.exe (UDP game traffic), claude.exe, svchost.exe etc. attributed. Unelevated: `E_ACCESSDENIED` |
| Observed DNS | ETW `Microsoft-Windows-DNS-Client` event 3008 (`QueryName`, `QueryResults`, header PID) | same as above | **VALIDATED elevated** — e.g. claude.exe → api.anthropic.com, ChatGPT.exe → chatgpt.com, with v4+v6 results and correct caller PID |
| Reverse DNS | `getnameinfo` (planned) | user | not implemented |

## Alternatives considered

- **TCP ESTATS (`GetPerTcpConnectionEStats`)** — exact per-connection bytes, but enabling collection (`SetPerTcpConnectionEStats`) needs admin, TCP only, and requires per-connection polling. Rejected as primary; possible fallback.
- **WFP callouts** — kernel driver; needs signing, far too invasive for an observation tool. Rejected.
- **WFP user-mode net events (`FwpmNetEventSubscribe`)** — admin, records allow/drop, not byte counts. Rejected.
- **Packet capture (Npcap)** — third-party driver, sees payloads (privacy conflict). Rejected.
- **NT Kernel Logger / `EVENT_TRACE_FLAG_NETWORK_TCPIP`** — admin only, single global session that conflicts with other tools. The manifest Kernel-Network provider gives the same data in a private named session.
- **Event-driven foreground (`SetWinEventHook(EVENT_SYSTEM_FOREGROUND)`)** — preferred for production (no polling latency); the PoC polls at 1 Hz to validate the identity chain first. Production will use the hook plus a slow safety poll.

## Collector privilege decision (proposed)

Per-user background process for everything that works unelevated (foreground, idle, connections, totals). Per-process bytes + DNS need an ETW session; least-privileged options, in order:
1. Add the user to **Performance Log Users** once (admin, one-time) → the per-user collector can create the ETW session without running elevated. *Must be validated: requires sign-out/in.*
2. Small elevated helper (scheduled task "run with highest privileges" or a service) that only runs the ETW session and streams aggregated per-PID counters over a named pipe ACL'd to the user.
Without either, Netra runs in **Degraded** mode: usage + connections + system-wide totals, and the UI says per-app bytes are unavailable.

## Accuracy cross-check (elevated run)

Physical NIC delta ↓ 4.3 MB / ↑ 1.5 MB. `warp-svc.exe` (Cloudflare WARP VPN) ↓ 4.1 MB / ↑ 1.2 MB ≈ physical, while the apps behind it summed to ≈ ↓ 3.6 MB / ↑ 0.93 MB. Interpretation: per-app ETW bytes are **pre-encapsulation payload**; the VPN process re-sends them (plus overhead) over the NIC. Summing all processes double-counts. Policy: known tunnel clients (`etw::is_tunnel_transport`) are shown as "tunnel transport" and excluded from app totals. Payload sizes exclude TCP/IP headers, so app totals are expected to be a few % below interface counters even without a VPN.

## Observed limitations (from the real runs)

- **VPN detection**: WARP's adapter is wintun, `IfType 53` (PROP_VIRTUAL), not 131, and holds no default route. Rule (`interfaces::is_tunnel`): non-hardware + up + media connected + type ∈ {23, 53, 131}. Validated: WARP detected; down WAN miniports ignored.

- **Polling misses short connections.** Two `curl` requests made during the run never appeared as owned connections; they closed between 2 s polls. ETW (when available) covers bytes; connection *lists* remain best-effort snapshots.
- **`TIME_WAIT` sockets have PID 0.** Ownership is lost after close; we carry the PID from earlier sightings of the same 4-tuple, otherwise drop.
- **Service processes** (svchost etc.; resolved fine when elevated) often fail `PROCESS_QUERY_LIMITED_INFORMATION` unelevated → shown as `pid:N`. Production must label these "System service (unresolved)" rather than hiding them.
- **UDP has no remote address** in IP Helper tables. QUIC (HTTP/3, UDP 443) destinations are therefore invisible to connection snapshots; only ETW UDP events (with `daddr`) can attribute them.
- **Foreground ≠ activity**: games using raw input still update `GetLastInputInfo` (validated: idle stayed 0 while playing). Video watching without input will go idle after the threshold — by design, documented to users.
- **Shell/lock policy**: `LockApp.exe`, `LogonUI.exe`, `consent.exe`, Start/Search hosts are not counted. `explorer.exe` (File Explorer) *is* counted as an app.
- **Sleep/clock jumps**: a sample gap > 15 s or a backwards clock closes the session at the previous sample (unit tested), so sleep is never counted.
- **Process termination race**: PID may be reused; identity is keyed by (PID, image path, first-seen time), never PID alone.
- **Browsers / multi-process apps**: bytes are attributed to the process that owns the socket — for Chrome/Edge/Electron that is the network-service child, not the tab. Grouping by image path (and later by app identity) aggregates these.
- **VPN/tunnels**: `GetIfTable2` flags up tunnel/PPP interfaces; remote endpoints then may be the VPN server. Surfaced as an accuracy warning.
- **DNS**: DoH/DoT done inside the browser bypasses the DNS Client service and produces no 3008 events. Observed DNS is evidence of a lookup, not of a visit.
- **UWP/MSIX**: the image path is the package exe (e.g. under `WindowsApps`); package identity resolution is a later step.

## Expected overhead (to be measured, not claimed)

Kernel-Network emits one event per send/recv call; at high throughput this can be thousands of events/s. Mitigation: aggregate per PID in memory and flush per second. Measurement procedure lives in `PERFORMANCE.md` once elevated validation is possible.
