use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use splitload_engine::{
    Engine, EngineError, Handle, HeaderMap, HeaderName, HeaderValue, Job, Options, SpeedLimit,
};
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

use crate::settings::{Lang, Settings, SettingsStore};
use crate::store::Store;
use crate::view::{self, ItemView, Live, Record, Status};

pub const ITEM_EVENT: &str = "splitload://item";
pub const REMOVED_EVENT: &str = "splitload://removed";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRequest {
    pub urls: Vec<String>,
    pub dir: String,
    pub name: Option<String>,
    pub connections: Option<usize>,
    pub sha256: Option<String>,
    #[serde(default, skip_deserializing)]
    pub headers: Vec<(String, String)>,
}

struct Entry {
    rec: Record,
    live: Live,
    pauser: Option<CancellationToken>,
}

impl Entry {
    fn view(&self) -> ItemView {
        ItemView::new(&self.rec, &self.live)
    }

    fn running(&self) -> bool {
        self.pauser.is_some()
    }
}

struct Inner {
    entries: Vec<Entry>,
    next_id: u64,
}

pub struct Downloads {
    app: AppHandle,
    engine: Engine,
    store: Store,
    settings_store: SettingsStore,
    settings: Mutex<Settings>,
    limit: SpeedLimit,
    lang: std::sync::atomic::AtomicU8,
    inner: Mutex<Inner>,
}

impl Downloads {
    pub fn new(app: AppHandle, data_dir: PathBuf) -> Result<Arc<Self>, String> {
        let engine = Engine::new().map_err(|e| e.to_string())?;
        let settings_store = SettingsStore::new(data_dir.clone());
        let settings = settings_store.load();
        let limit = SpeedLimit::new(settings.speed_limit);
        let store = Store::new(data_dir);
        let records = store.load();
        let next_id = records.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        let entries = records
            .into_iter()
            .map(|rec| Entry {
                rec,
                live: Live::default(),
                pauser: None,
            })
            .collect();
        Ok(Arc::new(Self {
            app,
            engine,
            store,
            settings_store,
            settings: Mutex::new(settings),
            limit,
            lang: std::sync::atomic::AtomicU8::new(Lang::En as u8),
            inner: Mutex::new(Inner { entries, next_id }),
        }))
    }

    pub fn list(&self) -> Vec<ItemView> {
        self.inner
            .lock()
            .unwrap()
            .entries
            .iter()
            .map(Entry::view)
            .collect()
    }

    pub fn add(self: &Arc<Self>, req: AddRequest) -> Result<Vec<u64>, String> {
        let urls: Vec<String> = req
            .urls
            .iter()
            .map(|u| u.trim().to_string())
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
            .collect();
        if urls.is_empty() {
            return Err("url".into());
        }
        let single = urls.len() == 1;
        let sha = req.sha256.filter(|s| !s.trim().is_empty() && single);
        let name = req.name.filter(|s| !s.trim().is_empty() && single);
        let connections = req
            .connections
            .unwrap_or_else(|| self.settings().connections)
            .clamp(1, 32);

        let mut ids = Vec::new();
        let mut views = Vec::new();
        {
            let mut inner = self.inner.lock().unwrap();
            for url in urls {
                let id = inner.next_id;
                inner.next_id += 1;
                let rec = Record {
                    id,
                    url,
                    dir: req.dir.clone(),
                    name: name.clone(),
                    connections,
                    sha256: sha.clone(),
                    status: Status::Queued,
                    path: None,
                    error: None,
                    total: None,
                    downloaded: 0,
                    added_at: now(),
                    headers: req.headers.clone(),
                    active_ms: 0,
                    run_started_ms: None,
                    finished_at: None,
                    single_bps: 0.0,
                };
                let entry = Entry {
                    rec,
                    live: Live::default(),
                    pauser: None,
                };
                views.push(entry.view());
                inner.entries.push(entry);
                ids.push(id);
            }
        }
        views.into_iter().for_each(|v| self.emit(v));
        self.save();
        self.pump();
        Ok(ids)
    }

    pub fn pause(self: &Arc<Self>, id: u64) {
        let view = {
            let mut inner = self.inner.lock().unwrap();
            let Some(e) = inner.entries.iter_mut().find(|e| e.rec.id == id) else {
                return;
            };
            if let Some(p) = &e.pauser {
                p.cancel();
                return;
            }
            if e.rec.status != Status::Queued {
                return;
            }
            e.rec.status = Status::Paused;
            e.view()
        };
        self.emit(view);
        self.save();
    }

    pub fn resume(self: &Arc<Self>, id: u64) {
        let view = {
            let mut inner = self.inner.lock().unwrap();
            let Some(e) = inner.entries.iter_mut().find(|e| e.rec.id == id) else {
                return;
            };
            if !matches!(e.rec.status, Status::Paused | Status::Failed) || e.running() {
                return;
            }
            e.rec.status = Status::Queued;
            e.rec.error = None;
            e.view()
        };
        self.emit(view);
        self.save();
        self.pump();
    }

    pub fn remove(self: &Arc<Self>, id: u64, delete_file: bool) {
        let entry = {
            let mut inner = self.inner.lock().unwrap();
            let Some(i) = inner.entries.iter().position(|e| e.rec.id == id) else {
                return;
            };
            inner.entries.remove(i)
        };
        if let Some(p) = &entry.pauser {
            p.cancel();
        }
        let _ = self.app.emit(REMOVED_EVENT, id);
        self.save();

        let mut doomed = Vec::new();
        match (&entry.rec.path, entry.rec.status) {
            (Some(path), Status::Done) if delete_file => doomed.push(PathBuf::from(path)),
            (_, Status::Done) => {}
            _ => {
                if let Some(name) = &entry.rec.name {
                    let part = Path::new(&entry.rec.dir).join(format!("{name}.splitload-part"));
                    doomed.push(PathBuf::from(format!("{}.json", part.display())));
                    doomed.push(part);
                }
            }
        }
        if !doomed.is_empty() {
            // worker dosyayı hala tutuyo olabilir, birkaç kez dene
            tauri::async_runtime::spawn(async move {
                for _ in 0..20 {
                    doomed.retain(|p| p.exists() && std::fs::remove_file(p).is_err());
                    if doomed.is_empty() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            });
        }
        self.pump();
    }

    pub fn set_language(&self, lang: Lang) {
        self.lang
            .store(lang as u8, std::sync::atomic::Ordering::Relaxed);
    }

    fn maybe_sort(&self, path: PathBuf) -> PathBuf {
        if !self.settings().sort_by_type {
            return path;
        }
        let lang = Lang::from_u8(self.lang.load(std::sync::atomic::Ordering::Relaxed));
        sort_into(&path, lang).unwrap_or(path)
    }

    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    pub fn set_settings(self: &Arc<Self>, next: Settings) -> Result<Settings, String> {
        let next = next.sanitized();
        self.settings_store.save(&next).map_err(|e| e.to_string())?;
        self.limit.set(next.speed_limit);
        *self.settings.lock().unwrap() = next.clone();
        self.pump();
        Ok(next)
    }

    pub fn download_dir(&self) -> Result<String, String> {
        if let Some(dir) = self.settings().download_dir {
            return Ok(dir);
        }
        use tauri::Manager;
        self.app
            .path()
            .download_dir()
            .map(|p| p.join("Splitload").to_string_lossy().into_owned())
            .map_err(|e| e.to_string())
    }

    pub fn add_from_browser(
        self: &Arc<Self>,
        urls: Vec<String>,
        referrer: Option<String>,
        cookies: Option<String>,
        user_agent: Option<String>,
    ) -> Result<usize, String> {
        if !self.settings().accept_browser {
            return Err("disabled".into());
        }
        if urls.len() > 200 {
            return Err("too many links".into());
        }
        // cookie sadece tek hostlu isteklerde, baska siteye sizmasin
        let one_host = urls
            .iter()
            .filter_map(|u| u.split('/').nth(2))
            .collect::<std::collections::HashSet<_>>()
            .len()
            == 1;
        let mut headers = Vec::new();
        if let Some(r) = referrer.filter(|r| r.starts_with("http")) {
            headers.push(("Referer".to_string(), r));
        }
        if let Some(ua) = user_agent {
            headers.push(("User-Agent".to_string(), ua));
        }
        if let Some(c) = cookies.filter(|c| !c.is_empty() && one_host) {
            headers.push(("Cookie".to_string(), c));
        }
        let req = AddRequest {
            urls,
            dir: self.download_dir()?,
            name: None,
            connections: None,
            sha256: None,
            headers,
        };
        self.add(req).map(|ids| ids.len())
    }

    pub fn locate(&self, id: u64) -> Option<(Option<PathBuf>, PathBuf)> {
        let inner = self.inner.lock().unwrap();
        let e = inner.entries.iter().find(|e| e.rec.id == id)?;
        Some((
            e.rec.path.as_ref().map(PathBuf::from),
            PathBuf::from(&e.rec.dir),
        ))
    }

    pub fn pump(self: &Arc<Self>) {
        let mut jobs = Vec::new();
        {
            let mut inner = self.inner.lock().unwrap();
            let settings = self.settings();
            if !settings.may_start(crate::settings::now_minutes()) {
                return;
            }
            let max_active = settings.max_active;
            let mut running = inner.entries.iter().filter(|e| e.running()).count();
            for e in inner.entries.iter_mut() {
                if running >= max_active {
                    break;
                }
                if e.rec.status != Status::Queued || e.running() {
                    continue;
                }
                let job = Job {
                    url: e.rec.url.clone(),
                    dir: PathBuf::from(&e.rec.dir),
                    file_name: e.rec.name.clone(),
                };
                let opts = Options {
                    connections: e.rec.connections,
                    sha256: e.rec.sha256.clone(),
                    speed_limit: Some(self.limit.clone()),
                    headers: header_map(&e.rec.headers),
                    ..Options::default()
                };
                let handle = self.engine.start(job, opts);
                e.pauser = Some(handle.pauser());
                e.rec.status = Status::Probing;
                e.rec.run_started_ms = Some(now_ms());
                jobs.push((e.rec.id, handle, e.view()));
                running += 1;
            }
        }
        for (id, handle, view) in jobs {
            self.emit(view);
            self.watch(id, handle);
        }
    }

    fn watch(self: &Arc<Self>, id: u64, handle: Handle) {
        let me = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut rx = handle.progress.clone();
            let fwd = {
                let me = me.clone();
                tokio::spawn(async move {
                    while rx.changed().await.is_ok() {
                        let p = rx.borrow_and_update().clone();
                        me.update(id, |rec, live| view::apply(rec, live, &p));
                    }
                })
            };
            let result = handle.wait().await;
            let _ = fwd.await;
            me.finish(id, result);
        });
    }

    fn update(&self, id: u64, f: impl FnOnce(&mut Record, &mut Live)) {
        let view = {
            let mut inner = self.inner.lock().unwrap();
            let Some(e) = inner.entries.iter_mut().find(|e| e.rec.id == id) else {
                return;
            };
            f(&mut e.rec, &mut e.live);
            e.view()
        };
        self.emit(view);
    }

    fn finish(self: &Arc<Self>, id: u64, result: Result<PathBuf, EngineError>) {
        let result = result.map(|p| self.maybe_sort(p));
        let view = {
            let mut inner = self.inner.lock().unwrap();
            let Some(e) = inner.entries.iter_mut().find(|e| e.rec.id == id) else {
                drop(inner);
                self.pump();
                return;
            };
            e.pauser = None;
            if let Some(start) = e.rec.run_started_ms.take() {
                e.rec.active_ms += now_ms().saturating_sub(start);
            }
            e.live.speed = 0.0;
            e.live.connections = 0;
            match result {
                Ok(path) => {
                    e.rec.status = Status::Done;
                    e.rec.finished_at = Some(now());
                    if let Some(n) = path.file_name() {
                        e.rec.name = Some(n.to_string_lossy().into_owned());
                    }
                    e.rec.path = Some(path.to_string_lossy().into_owned());
                    if let Some(t) = e.rec.total {
                        e.rec.downloaded = t;
                    }
                }
                Err(EngineError::Cancelled) => e.rec.status = Status::Paused,
                Err(err) => {
                    e.rec.status = Status::Failed;
                    e.rec.error = Some(error_code(&err));
                }
            }
            e.view()
        };
        self.emit(view);
        self.save();
        self.pump();
    }

    fn save(&self) {
        let records: Vec<Record> = self
            .inner
            .lock()
            .unwrap()
            .entries
            .iter()
            .map(|e| e.rec.clone())
            .collect();
        let _ = self.store.save(&records);
    }

    fn emit(&self, view: ItemView) {
        let _ = self.app.emit(ITEM_EVENT, view);
    }
}

fn error_code(e: &EngineError) -> String {
    match e {
        EngineError::Status { status, .. } => format!("http-{status}"),
        EngineError::Http(_) | EngineError::Truncated => "network".into(),
        EngineError::Io(_) | EngineError::Journal(_) => "disk".into(),
        EngineError::RemoteChanged | EngineError::BadRange => "changed".into(),
        EngineError::Checksum { .. } => "checksum".into(),
        EngineError::Url(_) => "url".into(),
        EngineError::Stalled => "stalled".into(),
        EngineError::Cancelled => "cancelled".into(),
    }
}

fn header_map(pairs: &[(String, String)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (k, v) in pairs {
        if let (Ok(k), Ok(v)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            map.insert(k, v);
        }
    }
    map
}

fn category(name: &str, lang: Lang) -> Option<&'static str> {
    let ext = name.rsplit_once('.')?.1.to_ascii_lowercase();
    let (en, tr, ru) = match ext.as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "m4v" | "wmv" | "flv" => {
            ("Video", "Video", "Видео")
        }
        "mp3" | "flac" | "wav" | "m4a" | "aac" | "ogg" | "opus" => ("Music", "Müzik", "Музыка"),
        "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "zst" | "iso" => {
            ("Archives", "Arşivler", "Архивы")
        }
        "exe" | "msi" | "msix" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "apk" => {
            ("Programs", "Programlar", "Программы")
        }
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "epub" | "csv"
        | "odt" | "md" => ("Documents", "Belgeler", "Документы"),
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "heic" | "avif" => {
            ("Pictures", "Resimler", "Изображения")
        }
        _ => return None,
    };
    Some(match lang {
        Lang::Tr => tr,
        Lang::Ru => ru,
        Lang::En => en,
    })
}

fn sort_into(path: &Path, lang: Lang) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let dir = path.parent()?.join(category(name, lang)?);
    std::fs::create_dir_all(&dir).ok()?;
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    let target = std::iter::once(dir.join(name))
        .chain((1..).map(|n| dir.join(format!("{stem} ({n}){ext}"))))
        .find(|p| !p.exists())?;
    std::fs::rename(path, &target).ok()?;
    Some(target)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn category_by_extension() {
        assert_eq!(category("ubuntu.ISO", Lang::Tr), Some("Arşivler"));
        assert_eq!(category("song.mp3", Lang::Ru), Some("Музыка"));
        assert_eq!(category("film.mkv", Lang::En), Some("Video"));
        assert_eq!(category("README", Lang::Tr), None);
    }

    #[test]
    fn sort_moves_and_avoids_clobbering() {
        let dir = std::env::temp_dir().join(format!("splitload-sort-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Belgeler")).unwrap();
        std::fs::write(dir.join("Belgeler").join("a.pdf"), b"old").unwrap();
        std::fs::write(dir.join("a.pdf"), b"new").unwrap();
        let moved = sort_into(&dir.join("a.pdf"), Lang::Tr).unwrap();
        assert_eq!(moved, dir.join("Belgeler").join("a (1).pdf"));
        assert_eq!(std::fs::read(&moved).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
