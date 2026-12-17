// Release builds are GUI-subsystem: no console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod pages;

fn main() {
    tauri::Builder::default()
        .manage(commands::Db::default())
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
        ])
        .run(tauri::generate_context!())
        .unwrap_or_else(|e| {
            eprintln!("Netra failed to start: {e}");
            std::process::exit(1);
        });
}
