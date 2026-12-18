//! Netra telemetry sources.
//!
//! Each module wraps exactly one Windows data source and returns plain Rust
//! values, so higher layers (session tracking, storage) stay testable without
//! Windows. See `docs/WINDOWS_TELEMETRY.md` for API choices and limitations.

pub mod connections;
pub mod etw;
pub mod foreground;
pub mod idle;
pub mod interfaces;
pub mod process;
pub mod sessions;
