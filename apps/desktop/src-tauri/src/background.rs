//! UI-side background loop (runs while the UI process lives, including when
//! the window is hidden in the tray): tray labels, alert notifications and
//! collector supervision.

use std::sync::atomic::Ordering;
use std::time::Duration;

use netra_collector::ipc::{self, Request};
use netra_storage::Store;
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::prefs::Prefs;
use crate::shell::EXITING;
use crate::tray::TrayItems;

fn fmt_dur(ms: i64) -> String {
    let m = ms / 60_000;
    if m >= 60 {
        format!("{}h {:02}m", m / 60, m % 60)
    } else {
        format!("{m}m")
    }
}

fn fmt_bytes(b: i64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1024.0 && i < 4 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

fn local_midnight() -> i64 {
    let now = netra_collector::now_ms();
    netra_collector::alerts::local_midnight(now)
}

fn status() -> Option<Value> {
    ipc::request(Request::Status)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn refresh_tray(app: &AppHandle) {
    let Some(items) = app.try_state::<TrayItems>() else {
        return;
    };
    let st = status();
    let state = st
        .as_ref()
        .and_then(|v| v["state"].as_str().map(String::from))
        .unwrap_or_else(|| "not running".into());
    let label = match state.as_str() {
        "active" => "Monitoring: On".to_string(),
        "paused" => "Monitoring: Paused".to_string(),
        "permission_required" => "Monitoring: On (no per-app traffic)".to_string(),
        other => format!("Monitoring: {}", other.replace('_', " ")),
    };
    let _ = items.state.set_text(label);
    let _ = items.toggle.set_text(if state == "paused" {
        "Resume monitoring"
    } else {
        "Pause monitoring"
    });
    let _ = items.toggle.set_enabled(st.is_some());

    let path = netra_collector::default_db();
    if let Ok(s) = Store::open_read_only(&path) {
        let (from, to) = (local_midnight(), netra_collector::now_ms() + 1);
        let active: i64 = s
            .usage_by_app(from, to)
            .map(|v| v.iter().map(|a| a.active_ms).sum())
            .unwrap_or(0);
        let (sent, recv) = s.network_totals(from, to).unwrap_or((0, 0));
        let measured = st
            .as_ref()
            .is_some_and(|v| v["capabilities"]["network_bytes"] == "active");
        let _ = items
            .screen
            .set_text(format!("Screen time: {}", fmt_dur(active)));
        let (d, u) = if measured || sent + recv > 0 {
            (fmt_bytes(recv), fmt_bytes(sent))
        } else {
            ("not measured".into(), "not measured".into())
        };
        let _ = items.down.set_text(format!("Download: {d}"));
        let _ = items.up.set_text(format!("Upload: {u}"));
    }
}

/// Newest alert id at start: only alerts created after the UI started are
/// announced, so opening Netra never replays old notifications.
fn max_alert_id(s: &Store) -> i64 {
    s.list_alerts(1)
        .ok()
        .and_then(|v| v.first().map(|a| a.id))
        .unwrap_or(0)
}

pub fn spawn(app: AppHandle) {
    std::thread::Builder::new()
        .name("netra-ui-bg".into())
        .spawn(move || {
            // The user asked Netra to always run with permission to read network
            // events: while the elevated collector task is not installed, request
            // it (Windows shows its UAC prompt) every time the app opens. Once
            // approved, the task starts the collector at each sign-in, no prompt.
            if !netra_collector::task::installed() {
                match crate::shell::enable_measurement() {
                    Ok(v) if v["cancelled"] == true => {
                        eprintln!("network permission declined; will ask again next start")
                    }
                    Ok(_) => {}
                    Err(e) => eprintln!("network permission request failed: {e:?}"),
                }
            }
            let mut last_alert = Store::open_read_only(&netra_collector::default_db())
                .map(|s| max_alert_id(&s))
                .unwrap_or(0);
            let mut tick: u64 = 0;
            loop {
                if EXITING.load(Ordering::SeqCst) {
                    return;
                }
                // Supervision: keep monitoring alive while Netra runs.
                if tick.is_multiple_of(6)
                    && status().is_none()
                    && !EXITING.load(Ordering::SeqCst)
                    && let Err(e) = crate::commands::start_collector()
                {
                    eprintln!("collector restart failed: {e:?}");
                }
                refresh_tray(&app);
                if app.state::<Prefs>().get().notify_alerts
                    && let Ok(s) = Store::open_read_only(&netra_collector::default_db())
                {
                    if let Ok(alerts) = s.list_alerts(20) {
                        let since = last_alert;
                        for a in alerts.iter().rev().filter(|a| a.id > since) {
                            let _ = app
                                .notification()
                                .builder()
                                .title(&a.title)
                                .body(&a.detail)
                                .show();
                            last_alert = last_alert.max(a.id);
                        }
                    }
                } else if let Ok(s) = Store::open_read_only(&netra_collector::default_db()) {
                    last_alert = last_alert.max(max_alert_id(&s));
                }
                tick += 1;
                std::thread::sleep(Duration::from_secs(5));
            }
        })
        .ok();
}
