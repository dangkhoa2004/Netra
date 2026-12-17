//! Structured JSON logs with daily rotation (7 files kept) in
//! `%LOCALAPPDATA%\Netra\logs`. Privacy: log lifecycle, counts and errors
//! only — never app names, hostnames, addresses or window titles.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{Builder, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

pub fn init(dir: &Path, console: bool) -> anyhow::Result<WorkerGuard> {
    std::fs::create_dir_all(dir)?;
    let appender = Builder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("collector")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let filter = EnvFilter::try_from_env("NETRA_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(fmt::layer().json().with_writer(writer).with_ansi(false))
        .with(console.then(|| fmt::layer().compact().with_writer(std::io::stderr)))
        .try_init()?;
    std::panic::set_hook(Box::new(|info| {
        tracing::error!(panic = %info, "collector panicked");
    }));
    Ok(guard)
}
