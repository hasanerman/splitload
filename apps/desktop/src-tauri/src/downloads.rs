use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use akis_engine::{Engine, EngineError, Handle, Job, Options};
use serde::Deserialize;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

use crate::store::Store;
use crate::view::{self, ItemView, Live, Record, Status};

const MAX_ACTIVE: usize = 3;
pub const ITEM_EVENT: &str = "akis://item";
pub const REMOVED_EVENT: &str = "akis://removed";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddRequest {
    pub urls: Vec<String>,
    pub dir: String,
    pub name: Option<String>,
    pub connections: Option<usize>,
    pub sha256: Option<String>,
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
    inner: Mutex<Inner>,
}

impl Downloads {
    pub fn new(app: AppHandle, data_dir: PathBuf) -> Result<Arc<Self>, String> {
        let engine = Engine::new().map_err(|e| e.to_string())?;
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
        let connections = req.connections.unwrap_or(8).clamp(1, 32);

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
                    let part = Path::new(&entry.rec.dir).join(format!("{name}.akis-part"));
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
            let mut running = inner.entries.iter().filter(|e| e.running()).count();
            for e in inner.entries.iter_mut() {
                if running >= MAX_ACTIVE {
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
                    ..Options::default()
                };
                let handle = self.engine.start(job, opts);
                e.pauser = Some(handle.pauser());
                e.rec.status = Status::Probing;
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
        let view = {
            let mut inner = self.inner.lock().unwrap();
            let Some(e) = inner.entries.iter_mut().find(|e| e.rec.id == id) else {
                drop(inner);
                self.pump();
                return;
            };
            e.pauser = None;
            e.live.speed = 0.0;
            e.live.connections = 0;
            match result {
                Ok(path) => {
                    e.rec.status = Status::Done;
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

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
