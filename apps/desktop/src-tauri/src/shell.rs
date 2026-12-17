//! Commands and helpers for tray/window/startup behaviour and the optional
//! elevated collector.

use std::sync::atomic::{AtomicBool, Ordering};

use netra_collector::ipc::{self, Request};
use netra_collector::task;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{CmdError, CmdResult};
use crate::prefs::{self, Prefs, UiPrefs};
use crate::winint::{self, Elevated};

/// Set when the user chose Exit, so the supervisor does not restart the collector.
pub static EXITING: AtomicBool = AtomicBool::new(false);

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn navigate(app: &AppHandle, page: &str) {
    show_main(app);
    let _ = app.emit("netra://navigate", page);
}

fn collector_exe() -> CmdResult<std::path::PathBuf> {
    let p = std::env::current_exe()
        .map_err(|e| CmdError::new("internal", e))?
        .with_file_name("netra-collector.exe");
    if p.exists() {
        Ok(p)
    } else {
        Err(CmdError::new(
            "not_found",
            format!("collector not found at {}", p.display()),
        ))
    }
}

fn wait_stopped() {
    for _ in 0..50 {
        if matches!(ipc::request(Request::Status), Err(e) if e.to_string().contains("not running"))
        {
            std::thread::sleep(std::time::Duration::from_millis(500));
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

fn wait_running() -> bool {
    (0..50).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(200));
        ipc::request(Request::Status).is_ok()
    })
}

/// Stops monitoring completely and quits the UI.
pub fn exit_netra(app: &AppHandle) {
    EXITING.store(true, Ordering::SeqCst);
    let _ = ipc::request(Request::Shutdown);
    app.exit(0);
}

#[tauri::command]
pub fn ui_prefs_get(prefs: tauri::State<'_, Prefs>) -> UiPrefs {
    let mut p = prefs.get();
    // The registry is the source of truth for launch-at-startup.
    p.launch_at_startup = winint::autostart_get().is_some();
    p
}

#[tauri::command(async)]
pub fn ui_prefs_set(prefs: tauri::State<'_, Prefs>, value: UiPrefs) -> CmdResult<UiPrefs> {
    value
        .validate()
        .map_err(|e| CmdError::new("invalid_argument", e))?;
    let exe = std::env::current_exe().map_err(|e| CmdError::new("internal", e))?;
    if value.launch_at_startup != winint::autostart_get().is_some() {
        winint::autostart_set(value.launch_at_startup, &exe)
            .map_err(|e| CmdError::new("registry", e))?;
    }
    prefs::save(&value).map_err(|e| CmdError::new("io", e))?;
    if let Ok(mut g) = prefs.0.lock() {
        *g = value.clone();
    }
    Ok(value)
}

#[tauri::command(async)]
pub fn network_permission() -> Value {
    json!({ "task_installed": task::installed() })
}

/// One UAC prompt: registers the elevated collector task, then replaces the
/// running (unelevated) collector with it.
#[tauri::command(async)]
pub fn enable_network_measurement() -> CmdResult<Value> {
    enable_measurement()
}

/// Shared by the Settings button and the automatic request at start-up.
pub fn enable_measurement() -> CmdResult<Value> {
    let exe = collector_exe()?;
    match winint::run_elevated(&exe, "install-task").map_err(|e| CmdError::new("elevation", e))? {
        Elevated::Cancelled => return Ok(json!({ "ok": false, "cancelled": true })),
        Elevated::Failed(code) => {
            return Err(CmdError::new(
                "elevation",
                format!("task setup failed (exit code {code})"),
            ));
        }
        Elevated::Ok => {}
    }
    let _ = ipc::request(Request::Shutdown);
    wait_stopped();
    task::run_now().map_err(|e| CmdError::new("task", e))?;
    Ok(json!({ "ok": wait_running() }))
}

#[tauri::command(async)]
pub fn disable_network_measurement() -> CmdResult<Value> {
    let exe = collector_exe()?;
    match winint::run_elevated(&exe, "uninstall-task").map_err(|e| CmdError::new("elevation", e))? {
        Elevated::Cancelled => return Ok(json!({ "ok": false, "cancelled": true })),
        Elevated::Failed(code) => {
            return Err(CmdError::new(
                "elevation",
                format!("task removal failed (exit code {code})"),
            ));
        }
        Elevated::Ok => {}
    }
    let _ = ipc::request(Request::Shutdown);
    wait_stopped();
    crate::commands::start_collector()?;
    Ok(json!({ "ok": wait_running() }))
}

#[tauri::command]
pub fn exit_app(app: AppHandle) {
    exit_netra(&app);
}
