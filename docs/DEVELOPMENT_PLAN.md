# Development Plan

## Environment (Phase 0, inspected 2026-12-17)
- Windows 11 Pro 10.0.26300, shell **not elevated**, user not in Performance Log Users
- Rust 1.100.1 (stable-x86_64-pc-windows-msvc), Visual Studio Community 2022 with VC tools
- Node 26.15.0, npm 11.21.3 (no pnpm — npm will be used)
- WebView2 runtime 159.0.4402.55

## Layout
```
Cargo.toml              workspace
crates/telemetry        Windows sources + pure session logic (tested)
crates/collector        netra-poc console binary (becomes the background collector)
docs/                   design and progress docs
```
Planned additions: `crates/storage` (rusqlite, migrations), `apps/desktop` (Tauri 2 + React).

## Phases
0 Environment — done. 1 Telemetry PoC — done except elevated validation. 2 Storage. 3 Background collector (+ named-pipe IPC, SetWinEventHook, WTS lock/power notifications). 4 Tauri foundation. 5 Design system. 6 Core UI. 7 Advanced features. 8 Windows integration. 9 Hardening. 10 Release.

## Library choices
- `windows` 0.61 for Win32 bindings (official Microsoft crate).
- `ferrisetw` 1.x for ETW real-time sessions (maintained, avoids hand-rolled TDH parsing).
- Storage: `rusqlite` (bundled) planned — synchronous, single-writer collector fits it better than sqlx's async pool.
