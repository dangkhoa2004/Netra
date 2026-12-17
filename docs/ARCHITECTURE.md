# Architecture

```
 Netra UI (Tauri, Phase 4+)                     netra-collector (per-user, background)
 ┌──────────────────────────┐  named pipe      ┌───────────────────────────────────────────┐
 │ React                    │  JSON request/   │ engine thread (1 s tick + events)          │
 │   ↕ Tauri commands       │  response        │   SessionTracker · ConnTracker · live rates│
 │ Rust backend ────────────┼─────────────────▶│ winevents thread: foreground hook,         │
 │   status/live/pause/...  │                  │   lock/unlock, suspend/resume, end-session │
 │   read-only SQL queries ─┼──┐               │ ipc thread: \\.\pipe\Netra.Collector.<SID> │
 └──────────────────────────┘  │               │ ETW thread (ferrisetw), when permitted     │
                               │  WAL readers  │ writer thread ── bounded queue (8) ──┐     │
                               └──────────────▶│                                      ▼     │
                                    %LOCALAPPDATA%\Netra\netra.db  ◀── single writer ──┘     │
                                               └───────────────────────────────────────────┘
```

## Decisions
- **Per-user background process, not a SYSTEM service.** Foreground, idle, lock and connection tables all work unelevated and are per-session concepts anyway. Only ETW (per-app bytes, DNS evidence) needs more privilege; without it the collector runs in `permission_required` state and says so. How to grant ETW with least privilege (Performance Log Users vs. a minimal elevated helper) is decided in Phase 8.
- **Collector is the only DB writer.** The UI reads SQLite directly (WAL) for history and uses IPC only for live data and control. No SQL crosses IPC.
- **std threads + channels, no async runtime.** All sources are blocking or callback-based (message loop, ETW callbacks, named pipe); Tokio would add weight without removing threads.
- **IPC = named pipe, one JSON line each way.** Closed command set: `status`, `live`, `pause`, `resume`, `reload_settings`, `shutdown`. DACL = current user only, remote clients rejected, first-instance flag against squatting, clients use identification-level impersonation.
- **Single instance** per logon session via `Local\Netra.Collector` mutex.

## Collector lifecycle
- Start: open/migrate DB (refuse newer schema), load settings, start ETW if allowed, start writer, event listener, IPC.
- Every 1 s: foreground + idle sample, ETW drain (live rates + per-minute accumulators). Every 2 s: connection snapshot → ConnTracker emits only new/changed/30 s refresh/closed. Every 5 s: batch → writer. Every 10 min (and 30 s after start): bounded retention cleanup.
- Foreground hook: session switches are recorded at the switch, not up to 1 s later.
- Lock / remote disconnect / suspend: close the current session, stop usage sampling; network keeps being measured (background traffic is real). Unlock/resume: continue.
- Pause (IPC): closes the session, stops all collection, drains-and-discards ETW counters; persisted (`collector.paused`) so it survives restarts.
- Stop (IPC, Ctrl+C, console close, logoff/shutdown `WM_ENDSESSION`): close session, blocking flush, stop writer, exit. End-session waits up to 4 s.
- Backpressure: if the writer queue is full, the engine merges into a backlog; above 50 000 records it sheds DNS then connection records (never sessions or byte counts) and counts them in `records_dropped`.
- Writer failures: retried twice with backoff; then counted, logged, and shown via `status.writer.last_error`.

## Crates
- `crates/telemetry` — Windows sources + pure session logic.
- `crates/storage` — SQLite schema, batch writes, queries, retention, backup.
- `crates/collector` — `netra-collector` binary (`run`, `status`, `live`, `pause`, `resume`, `reload`, `stop`, `report`).

## Desktop app (apps/desktop)
- React never sees SQL, paths or a shell. Tauri capabilities: `core:default` only; CSP restricts to self + IPC.
- Commands (all validated in Rust, all responses validated with Zod in TS): `collector_status`, `collector_live`, `collector_control(pause|resume)`, `start_collector`, `overview(range, bucketMs)` (range ≤ 400 days, bucket 1 min–1 day), `app_info`, and page queries `activity(edges)`, `applications(edges)`, `app_detail(appId, edges)`, `network(edges)`, `connections(filter)`. Edges are local hour/day boundaries computed by the UI (DST-correct) and validated in Rust (2–1,000 increasing values, ≤ 400 days).
- History is read from SQLite through a lazily opened **read-only** connection (`Store::open_read_only`: no migrations, refuses newer schema). Live data and control go over the collector pipe.
- Polling: status 2 s, live 1 s, Overview "today" 10 s. The collector measures independently of UI refresh.
- `start_collector` runs `netra-collector launch`, which spawns the real collector and exits, leaving it with no living parent. Verified: collector (same PID) survived closing the window and a forced kill of the UI.

## Not yet built
Restart-on-crash supervision and autostart (Phase 8: the UI/tray supervises the collector and a logon task starts it); hiding the console window when autostarted.
