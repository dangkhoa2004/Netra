# Features

Status: **Done** = implemented and verified on the real app; **Done (tests)** = implemented, verified by automated tests but not yet by hand; **Planned** = not built.

| Area | Status | Notes |
|---|---|---|
| Foreground usage tracking, idle trimming, session checkpoints | Done | event hook + 1 s sampling; idle default 5 min |
| Lock / sleep / logoff handling | Done (tests) | live check pending (TESTING.md) |
| Connections (TCP v4/v6, owner app) | Done | 2 s snapshots |
| Per-app bytes (TCP/UDP), DNS evidence | Done when ETW permitted | validated elevated in Phase 1; production privilege model in Phase 8 |
| VPN detection + tunnel-transport exclusion | Done | WARP validated |
| Overview | Done | metrics, top apps, network by app, live, usage timeline, chart, recent connections |
| Activity | Done | presets + custom range, hourly/daily chart, per-app breakdown, session history (latest 2,000) |
| Applications | Done | grouped by executable path; search, Used/Network filter, sortable columns, "n/m" when not measured |
| Application Details | Done | identity (exe, path, first seen), usage, network (TCP/UDP split), connections explorer, destinations |
| Network | Done (tests) | totals, protocol split, accuracy card, hourly/daily chart, live monitor, top down/up apps, top destinations; page not opened by hand yet |
| Live Monitor | Done when ETW permitted | 1 s rates from collector memory; shows "needs permission" otherwise |
| Connections explorer | Done | server-side search (IP prefix, hostname prefix, port, app), history/open-now, IPv4/IPv6, app filter, server-side sort, load more (≤ 1,000), copy IP/hostname/endpoint; search typed by hand not yet verified |
| Network Map, Analytics, Alerts, Settings, global search, export, backup/restore UI | Planned | Phase 7 |
| Tray, autostart, notifications, single-instance UI | Planned | Phase 8 |
| Publisher / product name | Planned | needed to tell apart same-named executables (e.g. two `claude.exe`) |
