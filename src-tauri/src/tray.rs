//! System tray: open, monitoring state, pause/resume, today's summary,
//! settings, and Exit (stops monitoring and quits).

use netra_collector::ipc::{self, Request};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

use crate::shell;

pub struct TrayItems {
    pub state: MenuItem<Wry>,
    pub toggle: MenuItem<Wry>,
    pub screen: MenuItem<Wry>,
    pub down: MenuItem<Wry>,
    pub up: MenuItem<Wry>,
}

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Netra", true, None::<&str>)?;
    let state = MenuItem::with_id(app, "state", "Monitoring: …", false, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "Pause monitoring", true, None::<&str>)?;
    let today = MenuItem::with_id(app, "today", "Today", false, None::<&str>)?;
    let screen = MenuItem::with_id(app, "screen", "Screen time: …", false, None::<&str>)?;
    let down = MenuItem::with_id(app, "down", "Download: …", false, None::<&str>)?;
    let up = MenuItem::with_id(app, "up", "Upload: …", false, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let exit = MenuItem::with_id(
        app,
        "exit",
        "Exit Netra (stop monitoring)",
        true,
        None::<&str>,
    )?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &sep()?,
            &state,
            &toggle,
            &sep()?,
            &today,
            &screen,
            &down,
            &up,
            &sep()?,
            &settings,
            &sep()?,
            &exit,
        ],
    )?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("window icon".into()))?;
    TrayIconBuilder::with_id("netra")
        .icon(icon)
        .tooltip("Netra — see what your apps are doing")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => shell::show_main(app),
            "settings" => shell::navigate(app, "settings"),
            "toggle" => {
                let paused = matches!(
                    ipc::request(Request::Status).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()),
                    Some(v) if v["state"] == "paused"
                );
                let _ = ipc::request(if paused { Request::Resume } else { Request::Pause });
                crate::background::refresh_tray(app);
            }
            "exit" => shell::exit_netra(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                shell::show_main(tray.app_handle());
            }
        })
        .build(app)?;
    app.manage(TrayItems {
        state,
        toggle,
        screen,
        down,
        up,
    });
    Ok(())
}
