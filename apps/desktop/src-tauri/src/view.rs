use serde::{Deserialize, Serialize};
use splitload_engine::{Phase, Progress};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Probing,
    Downloading,
    Verifying,
    Paused,
    Done,
    Failed,
}

impl Status {
    pub fn is_active(self) -> bool {
        matches!(self, Self::Probing | Self::Downloading | Self::Verifying)
    }

    pub fn from_phase(phase: Phase) -> Self {
        match phase {
            Phase::Probing => Self::Probing,
            Phase::Downloading => Self::Downloading,
            Phase::Verifying => Self::Verifying,
            Phase::Done => Self::Done,
            Phase::Paused => Self::Paused,
            Phase::Failed => Self::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: u64,
    pub url: String,
    pub dir: String,
    pub name: Option<String>,
    pub connections: usize,
    pub sha256: Option<String>,
    pub status: Status,
    pub path: Option<String>,
    pub error: Option<String>,
    pub total: Option<u64>,
    pub downloaded: u64,
    pub added_at: u64,
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    #[serde(default)]
    pub active_ms: u64,
    #[serde(default)]
    pub run_started_ms: Option<u64>,
    #[serde(default)]
    pub finished_at: Option<u64>,
    #[serde(default)]
    pub single_bps: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub speed: f64,
    pub connections: usize,
    pub limit: usize,
    pub max_connections: usize,
    pub throttles: u64,
    pub resumable: bool,
    pub resumed: bool,
    pub segments: Vec<[u64; 3]>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    pub id: u64,
    pub url: String,
    pub dir: String,
    pub name: Option<String>,
    pub status: Status,
    pub path: Option<String>,
    pub error: Option<String>,
    pub total: Option<u64>,
    pub downloaded: u64,
    pub added_at: u64,
    pub active_ms: u64,
    pub run_started_ms: Option<u64>,
    pub finished_at: Option<u64>,
    pub single_bps: f64,
    pub live: Live,
}

impl ItemView {
    pub fn new(rec: &Record, live: &Live) -> Self {
        Self {
            id: rec.id,
            url: rec.url.clone(),
            dir: rec.dir.clone(),
            name: rec.name.clone(),
            status: rec.status,
            path: rec.path.clone(),
            error: rec.error.clone(),
            total: rec.total,
            downloaded: rec.downloaded,
            added_at: rec.added_at,
            active_ms: rec.active_ms,
            run_started_ms: rec.run_started_ms,
            finished_at: rec.finished_at,
            single_bps: rec.single_bps,
            live: live.clone(),
        }
    }
}

pub fn apply(rec: &mut Record, live: &mut Live, p: &Progress) {
    rec.status = Status::from_phase(p.phase);
    if p.file_name.is_some() {
        rec.name = p.file_name.clone();
    }
    if p.total.is_some() {
        rec.total = p.total;
    }
    rec.downloaded = p.downloaded;
    // tek baglanti ne aliyo, tarayicinin normal indirmesiyle kiyas icin lazim
    if p.connections > 0 && p.speed > 0.0 {
        let per = p.speed / p.connections as f64;
        rec.single_bps = if rec.single_bps == 0.0 {
            per
        } else {
            rec.single_bps * 0.95 + per * 0.05
        };
    }
    *live = Live {
        speed: p.speed,
        connections: p.connections,
        limit: p.limit,
        max_connections: p.max_connections,
        throttles: p.throttles,
        resumable: p.resumable,
        resumed: p.resumed,
        segments: p.segments.clone(),
    };
}
