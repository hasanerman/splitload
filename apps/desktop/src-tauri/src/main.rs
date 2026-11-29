#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod commands;
mod downloads;
mod settings;
mod setup;
mod store;
mod view;

use std::sync::Arc;

use tauri::Manager;

use downloads::Downloads;

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let dl = Downloads::new(app.handle().clone(), dir.clone())?;
            let link = Arc::new(browser::Link::default());
            browser::start(dl.clone(), link.clone(), &dir);
            app.manage(link);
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
            commands::get_settings,
            commands::set_settings,
            commands::browser_status,
            commands::browsers,
            commands::open_extension_setup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running splitload");
}
