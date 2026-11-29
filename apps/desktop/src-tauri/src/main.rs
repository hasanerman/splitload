#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod downloads;
mod store;
mod view;

use tauri::Manager;

use downloads::Downloads;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let dl = Downloads::new(app.handle().clone(), dir)?;
            let starter = dl.clone();
            tauri::async_runtime::spawn(async move { starter.pump() });
            app.manage(dl);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list,
            commands::add,
            commands::pause,
            commands::resume,
            commands::remove,
            commands::open_file,
            commands::reveal,
            commands::default_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running akis");
}
