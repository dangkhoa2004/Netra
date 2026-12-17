# Database

SQLite via `rusqlite` (bundled SQLite, `backup` feature). Crate: `crates/storage`. Schema: `migrations/0001_init.sql`.

**Why SQLite, not .txt/.json:** decided with the user on 2026-12-17. SQLite is still a single local file (no server, no network). JSON was rejected because a continuously-writing collector would rewrite whole files, an interrupted write can corrupt the file, and year-long queries would need to load everything into memory. Human-readable output comes from CSV/JSON **export** instead.

Default location: `%LOCALAPPDATA%\Netra\netra.db` (+ `-wal`, `-shm`).

## Connection settings
- `journal_mode=WAL`: UI readers don't block the collector writer.
- `synchronous=NORMAL`: safe against app crashes; a power cut may lose the last commit, never corrupts.
- `foreign_keys=ON`, `busy_timeout=5s`.

## Write model
The collector is the **only writer**. It builds a `Batch` (sessions, network deltas, connections, DNS) and commits it in one transaction every 5 s. Measured: 40–114 records per commit in ~1–1.4 ms (debug build, dev machine). A crash loses at most the uncommitted batch.

## Tables
| Table | Purpose | Key points |
|---|---|---|
| `applications` | one row per app identity | `identity_key` = lower-cased image path; `unresolved` bucket for PID 0/4/exited/protected; `is_tunnel` for VPN clients |
| `usage_sessions` | foreground sessions | idle-trimmed; split by day **at query time** (clipping), so midnight and timezone changes need no rewrites |
| `network_minute` | payload bytes per app/minute/protocol | upserted (adds); `WITHOUT ROWID` |
| `network_hour` | rollup of old minute rows | rollup **moves** rows, so minute+hour never overlap |
| `connections` | observed TCP endpoints | unique on (pid, proto, local, remote); `last_seen_at` updated. **No per-connection bytes** (not measurable) |
| `dns_observations` | hostname evidence | `source` ∈ `dns_etw`, `reverse_dns`; queries prefer evidence from the same app |
| `settings`, `collector_status` | key/value | status e.g. `network_capability = active / permission_required` |
| `schema_migrations` | applied versions | forward-only; a DB newer than the build is refused |

All times are UTC epoch milliseconds.

**Migration 2** (`0002_session_checkpoints.sql`): unique `(application_id, pid, started_at)` on `usage_sessions`. The collector upserts the open session every 5 s (last write wins, so idle trimming can shorten it at close). Effects: "today" includes the session in progress; an abrupt kill loses ≤ 5 s of usage (verified: the checkpoint written before a forced kill was preserved).

## Retention (defaults, `Retention::default()`)
- minute network → rolled into hourly after **30 days**; hourly kept **365 days**
- connections and DNS evidence: **30 days**
- usage sessions: kept forever (small: ~1 row per app switch)

`cleanup_step` does bounded work (≤24 h of rollup, ≤5000 deletes per table) and reports `more`, so it runs incrementally without blocking startup.

## Indexes (verified by `EXPLAIN QUERY PLAN` in tests)
`usage_sessions(application_id, started_at)`, `(started_at)`, `(ended_at)`; `connections(application_id, first_seen_at)`, `(remote_address)`, `(last_seen_at)`; `network_minute(bucket_start)`; `network_hour(bucket_start)`; `dns_observations(address, observed_at)`, `(hostname)`.

## Backup
`Store::backup_to` uses the SQLite online backup API (correct with WAL, unlike a file copy); tested round-trip + `integrity_check`. Restore (stop collector, keep rollback copy, swap, verify) is Phase 7.

## Known gaps
- Large-dataset query timing not measured yet (Phase 9).
- A connection 4-tuple reused by the same PID later merges into one row.
- Hour buckets at a range edge count wholly toward the range they start in.
