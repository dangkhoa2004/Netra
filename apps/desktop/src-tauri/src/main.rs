// Release builds are GUI-subsystem: no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod commands;
mod insights;
mod manage;
mod pages;
mod prefs;
mod restore;
mod shell;
mod tray;
mod winint;

use tauri::{Manager, WindowEvent};
use tauri_plugin_window_state::StateFlags;

fn main() {
    let autostarted = std::env::args().any(|a| a == "--autostart");
    let ui_prefs = prefs::load();

    tauri::Builder::default()
        // Must be first: a second launch focuses the existing window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            shell::show_main(app)
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // Never restore VISIBLE (tray/start-minimized decide) or DECORATIONS
                // (the custom title bar requires the OS frame to stay off).
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE - StateFlags::DECORATIONS)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::Db::default())
        .manage(prefs::Prefs(std::sync::Mutex::new(ui_prefs.clone())))
        .setup(move |app| {
            tray::build(app.handle())?;
            // Started at logon with "start minimized": stay in the tray.
            if !(autostarted && ui_prefs.start_minimized) {
                shell::show_main(app.handle());
            }
            // Tray labels, alert notifications, collector supervision
            // (also starts the collector if it is not running).
            background::spawn(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window
                    .app_handle()
                    .state::<prefs::Prefs>()
                    .get()
                    .close_to_tray
            {
                // Close = hide to tray; monitoring continues. Exit is in the tray menu.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::collector_status,
            commands::collector_live,
            commands::collector_control,
            commands::start_collector,
            commands::overview,
            commands::app_info,
            pages::activity,
            pages::applications,
            pages::app_detail,
            pages::network,
            pages::connections,
            manage::settings_get,
            manage::settings_set,
            manage::clear_data,
            manage::storage_info,
            manage::open_folder,
            manage::backup_now,
            manage::restore_backup,
            manage::export_data,
            manage::alerts_list,
            manage::alerts_mark_read,
            insights::search,
            insights::analytics,
            insights::network_map,
            shell::ui_prefs_get,
            shell::ui_prefs_set,
            shell::network_permission,
            shell::enable_network_measurement,
            shell::disable_network_measurement,
            shell::exit_app,
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("Netra failed to start: {e}");
            std::process::exit(1);
        });
}
