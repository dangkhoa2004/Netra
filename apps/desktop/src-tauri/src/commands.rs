//! The complete command surface exposed to the web UI. Every argument is a
//! typed, validated value; nothing here accepts SQL, paths or shell input.

use std::sync::Mutex;

use netra_collector::ipc::{self, Request};
use netra_storage::{AppNetwork, AppUsage, ConnectionView, NetworkPoint, SessionView, Store};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_RANGE_MS: i64 = 400 * 86_400_000;

#[derive(Debug, Serialize)]
pub struct CmdError {
    code: &'static str,
    message: String,
}

impl CmdError {
    pub(crate) fn new(code: &'static str, e: impl std::fmt::Display) -> Self {
        Self {
            code,
            message: e.to_string(),
        }
    }
}

pub(crate) type CmdResult<T> = Result<T, CmdError>;

/// Lazily opened read-only database handle (the collector is the only writer).
#[derive(Default)]
pub struct Db(Mutex<Option<Store>>);

impl Db {
    /// Drops the read connection (required before replacing the database file).
    pub(crate) fn close(&self) {
        if let Ok(mut g) = self.0.lock() {
            *g = None;
        }
    }

    pub(crate) fn with<T>(
        &self,
        f: impl FnOnce(&Store) -> anyhow::Result<T>,
    ) -> CmdResult<Option<T>> {
        let mut guard = self
            .0
            .lock()
            .map_err(|_| CmdError::new("internal", "database lock poisoned"))?;
        if guard.is_none() {
            let path = netra_collector::default_db();
            if !path.exists() {
                return Ok(None); // collector has never run yet
            }
            *guard = Some(
                Store::open_read_only(&path)
                    .map_err(|e| CmdError::new("database", format!("{e:#}")))?,
            );
        }
        let store = guard
            .as_ref()
            .ok_or_else(|| CmdError::new("internal", "database unavailable"))?;
        match f(store) {
            Ok(v) => Ok(Some(v)),
            Err(e) => {
                *guard = None; // reopen next time (e.g. after restore or corruption repair)
                Err(CmdError::new("database", format!("{e:#}")))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Range {
    pub from: i64,
    pub to: i64,
}

impl Range {
    fn validate(self) -> CmdResult<Self> {
        if self.from >= self.to || self.to - self.from > MAX_RANGE_MS || self.from < 0 {
            return Err(CmdError::new(
                "invalid_argument",
                "range must satisfy 0 <= from < to and span <= 400 days",
            ));
        }
        Ok(self)
    }
}

pub(crate) fn collector(req: Request) -> CmdResult<Value> {
    match ipc::request(req) {
        Ok(s) => serde_json::from_str(&s).map_err(|e| CmdError::new("collector", e)),
        Err(e) if e.to_string().contains("not running") => {
            Ok(json!({ "ok": true, "state": "not_running" }))
        }
        Err(e) => Err(CmdError::new("collector", e)),
    }
}

#[tauri::command(async)]
pub fn collector_status() -> CmdResult<Value> {
    collector(Request::Status)
}

#[tauri::command(async)]
pub fn collector_live() -> CmdResult<Value> {
    collector(Request::Live)
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlAction {
    Pause,
    Resume,
}

#[tauri::command(async)]
pub fn collector_control(action: ControlAction) -> CmdResult<Value> {
    collector(match action {
        ControlAction::Pause => Request::Pause,
        ControlAction::Resume => Request::Resume,
    })
}

/// Starts the collector via `netra-collector launch`, which spawns the real
/// collector as an orphan and exits, so the collector outlives the UI (and
/// any process-tree kill of the UI). Single-instance is enforced by the
/// collector itself.
#[tauri::command(async)]
pub fn start_collector() -> CmdResult<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let exe = std::env::current_exe()
        .map_err(|e| CmdError::new("internal", e))?
        .with_file_name("netra-collector.exe");
    if !exe.exists() {
        return Err(CmdError::new(
            "not_found",
            format!("collector binary not found at {}", exe.display()),
        ));
    }
    // If the user enabled per-app network measurement, the collector runs
    // from the elevated logon task; start that instead (no UAC prompt).
    if netra_collector::task::installed() {
        return netra_collector::task::run_now().map_err(|e| CmdError::new("task", e));
    }
    let status = std::process::Command::new(&exe)
        .arg("launch")
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| CmdError::new("spawn", e))?;
    if !status.success() {
        return Err(CmdError::new(
            "spawn",
            format!("collector launcher exited with {status}"),
        ));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct Overview {
    pub db_available: bool,
    pub total_active_ms: i64,
    pub apps: Vec<AppUsage>,
    pub sessions: Vec<SessionView>,
    pub bytes_sent: i64,
    pub bytes_recv: i64,
    pub network_apps: Vec<AppNetwork>,
    pub network_series: Vec<NetworkPoint>,
    pub connection_count: i64,
    pub recent_connections: Vec<ConnectionView>,
    pub interfaces: Vec<netra_storage::InterfaceTotal>,
}

#[tauri::command(async)]
pub fn overview(db: tauri::State<'_, Db>, range: Range, bucket_ms: i64) -> CmdResult<Overview> {
    let r = range.validate()?;
    if !(60_000..=86_400_000).contains(&bucket_ms) {
        return Err(CmdError::new(
            "invalid_argument",
            "bucket_ms must be between 1 minute and 1 day",
        ));
    }
    let data = db.with(|s| {
        let apps = s.usage_by_app(r.from, r.to)?;
        let (bytes_sent, bytes_recv) = s.network_totals(r.from, r.to)?;
        Ok(Overview {
            db_available: true,
            total_active_ms: apps.iter().map(|a| a.active_ms).sum(),
            apps,
            sessions: s.sessions_in_range(r.from, r.to, 5_000)?,
            bytes_sent,
            bytes_recv,
            network_apps: s
                .network_by_app(r.from, r.to)?
                .into_iter()
                .take(10)
                .collect(),
            network_series: s.network_series(r.from, r.to, bucket_ms)?,
            connection_count: s.count_connections(r.from, r.to)?,
            recent_connections: s.recent_connections(12)?,
            interfaces: s.interface_totals(r.from, r.to)?,
        })
    })?;
    Ok(data.unwrap_or(Overview {
        db_available: false,
        total_active_ms: 0,
        apps: vec![],
        sessions: vec![],
        bytes_sent: 0,
        bytes_recv: 0,
        network_apps: vec![],
        network_series: vec![],
        connection_count: 0,
        recent_connections: vec![],
        interfaces: vec![],
    }))
}

#[tauri::command]
pub fn app_info() -> Value {
    json!({ "version": env!("CARGO_PKG_VERSION"), "data_dir": netra_collector::data_dir() })
}
