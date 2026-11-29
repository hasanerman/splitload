use std::path::PathBuf;

use crate::view::{Record, Status};

pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            path: dir.join("downloads.json"),
        }
    }

    pub fn load(&self) -> Vec<Record> {
        let Ok(bytes) = std::fs::read(&self.path) else {
            return Vec::new();
        };
        let mut records: Vec<Record> = serde_json::from_slice(&bytes).unwrap_or_default();
        // kapanırken calısanlar yarıda kaldı, sıraya geri al ki kendi devam etsin
        for r in &mut records {
            if r.status.is_active() {
                r.status = Status::Queued;
            }
            r.run_started_ms = None;
        }
        records
    }

    pub fn save(&self, records: &[Record]) -> std::io::Result<()> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(records)?)?;
        std::fs::rename(tmp, &self.path)
    }
}
