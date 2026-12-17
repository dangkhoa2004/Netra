# Progress

## Current phase
Phase 6 — Core UI: COMPLETE (2026-12-17). Next: Phase 7 advanced features.

## Completed
- Phase 0 environment inspection (see DEVELOPMENT_PLAN.md).
- `crates/telemetry`: foreground, idle, process path, TCP/UDP v4/v6 tables, interface totals, ETW (Kernel-Network bytes + DNS-Client 3008), `SessionTracker` (switch / idle trim / lock / sleep gap / clock-backwards).
- `netra-poc` console collector, run unelevated and elevated (results in WINDOWS_TELEMETRY.md).
- Validated elevated: per-process TCP+UDP bytes (17,214 ETW events / 30 s), DNS evidence with caller PID, IPv4+IPv6.
- Phase 2: `crates/storage` (SQLite, WAL, migrations, app identity, sessions, network minute/hour, connections, DNS evidence, retention/rollup, online backup). Collector writes 5 s batches; report is read back from the DB. Verified live (unelevated): sessions + connections persisted across two runs. Storage format chosen with user: SQLite `.db` (see DATABASE.md).
- Phase 3: `netra-collector` (run/status/live/pause/resume/reload/stop/report). Engine + writer thread (bounded queue, backlog shedding), event listener (foreground hook, WTS lock, power, end-session), secured named-pipe IPC, ConnTracker (TIME_WAIT keeps owner, writes only changes), settings from DB, persisted pause, single instance, JSON logs with 7-day rotation. Verified live unelevated (see TESTING.md). Design in ARCHITECTURE.md.
- Phase 4: `apps/desktop` — Tauri 2 + React 19 + TS 7 (strict, noUncheckedIndexedAccess) + Vite 8 + Tailwind 4 + TanStack Query + Zustand (sidebar/range only) + Zod-validated IPC + React Router (hash) + Recharts. Backend commands: collector_status/live/control, start_collector, overview, app_info. Read-only DB access. Overview page (metrics, top apps, network by app, live panel, usage timeline, network chart, recent connections with evidence labels, accuracy notices). Other routes show an honest "not built yet".
- Phase 4 fixes found by running the real app: (1) open sessions now checkpointed every 5 s (migration 2) — previously "today" showed 0 s until the user switched apps; (2) collector is started via `netra-collector launch` (orphaned) so it survives the UI closing or crashing.
- Phase 5: tokens (dark/light/system, comfortable/compact), components in `src/components/ui` (Button, Badge/EvidenceBadge, Card/Stat/Page, Tooltip, ConfirmDialog/Dialog, Select, Switch, Segmented, Tabs, DateRangeControl with custom range, virtualized DataTable, Empty/Error/Loading states), sidebar theme toggle, dev-only gallery `#/dev/ui` (excluded from prod bundle: verified). Overview migrated. WCAG contrast computed: spec muted text #697586 failed AA (3.9:1) → #7C8796; light status colors darkened. See DESIGN_SYSTEM.md.
- Phase 6: storage `explore.rs` (app summaries, app info, clipped session rows, edge-bucketed usage+network series, TCP/UDP totals) and `connq.rs` (connection explorer: filters, index-assisted search, whitelisted server-side sort, paging + total; destinations with hostname evidence). Tauri `pages.rs`: activity, applications, app_detail, network, connections (validated edges/ranges). Pages: Activity, Applications, Application Details (Usage/Network/Connections/Destinations tabs), Network (+ Live Monitor), Connections. Verified in the release app on real data (screenshots in docs/screenshots/*-phase6.jpg). See FEATURES.md.
- Found + fixed: VPN (Cloudflare WARP, wintun type 53) not detected; VPN client bytes double-counted app traffic -> tunnel-transport exclusion.

## In progress
- Decision: privilege model for the ETW session (elevated helper vs Performance Log Users).

## Remaining
Phases 2–10 (storage, background collector, Tauri UI, advanced features, integration, hardening, release).

## Known issues
See KNOWN_LIMITATIONS.md.

## Tests
Rust `cargo test`: 52 passed; clippy 0 warnings. Frontend: `npm test` 10 passed, `tsc -b` strict OK, oxlint 0 findings, production build OK. Details in TESTING.md.

## Current blockers
None. Per-app bytes in production still need ETW privilege (decision deferred to Phase 8: Performance Log Users vs elevated helper).

## Next action
1. Rebuild the release app (source has two small Phase 6 polish fixes not yet in `target/release`: hover titles on truncated cells, narrower connection columns).
2. Phase 7: Settings (incl. Privacy → Data Storage, retention, clear data with confirmation, diagnostics), Analytics, Alerts, Network Map, global search, CSV/JSON export, backup/restore UI.
3. Publisher/product name via file version info (disambiguates same-named executables).
4. Still manual: lock / sleep / logoff / elevated run; Network page and typed connection search by hand.
