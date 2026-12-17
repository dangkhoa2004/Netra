# Testing

## Automated
`cargo test` — 44 tests (2026-12-17): telemetry 20 (some call live Windows APIs: own TCP listener and IPv6 UDP socket observed with correct PID, GetIfTable2), storage 16, collector 8 (connection tracker, settings, IPC request validation, user SID, Windows message mapping).
`cargo clippy --workspace --all-targets` — 0 warnings.

## Collector smoke test (verified live 2026-12-17, unelevated)
```powershell
cargo build
.\target\debug\netra-collector.exe run --console          # terminal 1
.\target\debug\netra-collector.exe run                    # terminal 2: must refuse (single instance)
.\target\debug\netra-collector.exe status                 # state, capabilities, writer stats
.\target\debug\netra-collector.exe live                   # foreground + per-app rates
.\target\debug\netra-collector.exe pause ; .\target\debug\netra-collector.exe resume
.\target\debug\netra-collector.exe stop                   # clean flush + exit
.\target\debug\netra-collector.exe report                 # last 24 h from the DB
```
Observed: second instance refused; `permission_required` reported unelevated; forged `{"cmd":"exec"}` rejected; 28 s run with 6.4 s paused stored 20 s of usage; clean stop logged.

## Desktop app (verified live 2026-12-17)
- `npm run build` (tsc strict + vite), `npx oxlint src`, `npm test` (6: formatting, endpoint/IPv6, TCP states, local-day ranges incl. DST).
- Release app launched through Explorer (outside any dev job), on a fresh `%LOCALAPPDATA%\Netra`: honest empty state → Start → database created, status "Permission required", accuracy notices (ETW permission, WARP tunnel), live foreground, connections.
- Pause/resume from the sidebar badge round-trips to the collector.
- Window closed with X → collector kept running (same PID); UI force-killed → collector kept running; reopened UI reconnected and showed usage recorded while the UI was closed.
- Screenshot: `docs/screenshots/overview-phase4.jpg`.

Tooling notes: the Claude Code desktop session virtualizes `%LOCALAPPDATA%`, so collectors started from the agent's shell write to a private copy; real-user tests must launch via Explorer. `tauri dev` force-kills the app's process tree/job on rebuild — collector survival can only be tested with a normally launched build.

## Design system (verified 2026-12-17 in the browser pane, dev gallery)
- Dark and light themes render; WCAG contrast computed for every text token on bg/surface/elevated (all ≥ 4.5:1 after token fixes).
- Custom range: reversed dates show "Start date must be on or before end date." and disable Apply; a valid range applies and the trigger reads "Dec 15 – Dec 16, 2026".
- ConfirmDialog opens with focus on Cancel; pressing Enter cancels (no destructive action fired).
- DataTable with 20,000 rows renders 20 row elements (`aria-rowcount` 20001).
- Production bundle contains no gallery sample data (`grep sample-app dist` → 0 files).
- Release app rebuilt and relaunched via Explorer: Overview on real data (8 min, 7 apps, 123 connections) with the new components; collector kept running across rebuilds. Screenshot: `docs/screenshots/overview-phase5.jpg`.

## Core pages (verified 2026-12-17)
- Storage tests: series bucketing across hour boundaries (sessions split, bytes by bucket start), app summaries, clipped session rows, protocol totals, connection search (IP prefix, case-insensitive hostname prefix, port, app name contains), `%` and SQL-injection text treated literally, IPv6 filter, "seen since" filter, server-side sort + offset paging with total, destinations grouping with hostname evidence, edge validation.
- Frontend tests: local hourly/daily edges (start/end preserved, local midnights).
- Release app via Explorer, real data: Activity (17 min, 8 apps, 53 sessions, hourly chart, history), Applications (23 apps, n/m shown for unmeasured bytes), Application Details for chrome (path, 52 s, 55 connections / 27 addresses; Destinations and Connections tabs), Connections page (366 rows, sorted by last seen).
- Not exercised by hand (user was using the mouse, so UI driving stopped): Network page, typing a search in the Connections page.

## Manual tests still to perform (not yet verified)
| Scenario | Steps | Expected |
|---|---|---|
| Foreground hook | collector running, switch apps quickly | sessions split at each switch (`report`) |
| Lock | Win+L for 1 min, unlock | log `usage suspended`/`session unlocked`; no usage during lock |
| Sleep | Start → Sleep, wake | log `Suspend`/`resumed from sleep`; no usage while asleep |
| Logoff/shutdown | sign out with collector running | log `collector stopped cleanly` (reason signal) |
| Elevated ETW | run collector from an admin terminal | `status.capabilities.network_bytes = active`; `live` shows per-app rates; `report` shows non-zero bytes |
| Idle | leave input idle > threshold (set `monitoring.idle_threshold_secs` to 60 + `reload`) | session ends at last input |
