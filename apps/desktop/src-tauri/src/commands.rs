use std::sync::Arc;

use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::browser::{Link, LinkStatus};
use crate::downloads::{AddRequest, Downloads};
use crate::settings::Settings;
use crate::setup::{self, BrowserInfo};
use crate::view::ItemView;

type Dl<'a> = State<'a, Arc<Downloads>>;

#[tauri::command]
pub async fn list(dl: Dl<'_>) -> Result<Vec<ItemView>, String> {
    Ok(dl.list())
}

#[tauri::command]
pub async fn add(dl: Dl<'_>, req: AddRequest) -> Result<Vec<u64>, String> {
    dl.add(req)
}

#[tauri::command]
pub async fn pause(dl: Dl<'_>, id: u64) -> Result<(), String> {
    dl.pause(id);
    Ok(())
}

#[tauri::command]
pub async fn resume(dl: Dl<'_>, id: u64) -> Result<(), String> {
    dl.resume(id);
    Ok(())
}

#[tauri::command]
pub async fn remove(dl: Dl<'_>, id: u64, delete_file: bool) -> Result<(), String> {
    dl.remove(id, delete_file);
    Ok(())
}

#[tauri::command]
pub async fn open_file(app: AppHandle, dl: Dl<'_>, id: u64) -> Result<(), String> {
    let (file, _) = dl.locate(id).ok_or("missing")?;
    let path = file.ok_or("not finished")?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn reveal(app: AppHandle, dl: Dl<'_>, id: u64) -> Result<(), String> {
    let (file, dir) = dl.locate(id).ok_or("missing")?;
    match file.filter(|f| f.exists()) {
        Some(f) => app.opener().reveal_item_in_dir(f),
        None => app.opener().open_path(dir.to_string_lossy(), None::<&str>),
    }
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn default_dir(dl: Dl<'_>) -> Result<String, String> {
    dl.download_dir()
}

#[tauri::command]
pub async fn get_settings(dl: Dl<'_>) -> Result<Settings, String> {
    Ok(dl.settings())
}

#[tauri::command]
pub async fn set_settings(
    app: AppHandle,
    dl: Dl<'_>,
    settings: Settings,
) -> Result<Settings, String> {
    use tauri_plugin_autostart::ManagerExt;
    let saved = dl.set_settings(settings)?;
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) != saved.launch_at_startup {
        let r = if saved.launch_at_startup {
            auto.enable()
        } else {
            auto.disable()
        };
        r.map_err(|e| e.to_string())?;
    }
    Ok(saved)
}

#[tauri::command]
pub async fn open_folder(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| e.to_string())
}

const REPO_URL: &str = "https://github.com/hasanerman/splitload";

#[tauri::command]
pub async fn open_repo(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(REPO_URL, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn open_releases(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(format!("{REPO_URL}/releases"), None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub async fn set_language(
    dl: Dl<'_>,
    tray: State<'_, crate::tray::Tray>,
    lang: String,
) -> Result<(), String> {
    let lang = crate::settings::Lang::from_code(&lang);
    dl.set_language(lang);
    tray.relabel(lang);
    Ok(())
}

#[tauri::command]
pub async fn browsers() -> Result<Vec<BrowserInfo>, String> {
    Ok(setup::browsers())
}

#[tauri::command]
pub async fn open_extension_setup(app: AppHandle, id: String) -> Result<setup::SetupInfo, String> {
    setup::open_setup(&app, &id)
}

#[tauri::command]
pub async fn browser_status(link: State<'_, Arc<Link>>) -> Result<LinkStatus, String> {
    Ok(link.status())
}
