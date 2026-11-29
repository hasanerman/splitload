#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod commands;
mod downloads;
mod settings;
mod setup;
mod store;
mod tray;
mod view;

use std::sync::Arc;

use tauri::Manager;

use downloads::Downloads;

const HIDDEN: &str = "--hidden";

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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN]),
        ))
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            let dl = Downloads::new(app.handle().clone(), dir.clone())?;
            let link = Arc::new(browser::Link::default());
            browser::start(dl.clone(), link.clone(), &dir);
            app.manage(link);
            app.manage(tray::build(app.handle())?);
            let starter = dl.clone();
            tauri::async_runtime::spawn(async move {
                // zamanlayici icin dakikada bi kuyruga bak
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(30));
                loop {
                    tick.tick().await;
                    starter.pump();
                }
            });
            if std::env::args().any(|a| a == HIDDEN)
                && let Some(w) = app.get_webview_window("main")
            {
                let _ = w.hide();
            }
            app.manage(dl);
            Ok(())
        })
        .on_window_event(|window, event| {
            // kapatinca indirmeler dursun istemiyoz, tepsiye sakla
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let dl = window.state::<Arc<Downloads>>();
                if dl.settings().close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list,
            commands::open_folder,
            commands::open_releases,
            commands::quit,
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
            commands::set_language,
            commands::open_repo,
            commands::open_extension_setup,
        ])
        .run(tauri::generate_context!())
        .expect("error while running splitload");
}
