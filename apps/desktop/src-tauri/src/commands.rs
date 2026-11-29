use std::sync::Arc;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::downloads::{AddRequest, Downloads};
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
pub async fn default_dir(app: AppHandle) -> Result<String, String> {
    app.path()
        .download_dir()
        .map(|p| p.to_string_lossy().into_owned())
        .map_err(|e| e.to_string())
}
