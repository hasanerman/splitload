use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::header::HeaderMap;
use reqwest::{Client, Url};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};
use tokio_util::sync::CancellationToken;

use crate::error::{EngineError, Result};
use crate::journal::Journal;
use crate::limiter::SpeedLimit;
use crate::naming;
use crate::plan::Plan;
use crate::probe;
use crate::ramp::Ramp;
use crate::storage::Storage;
use crate::worker::{self, Ctx};

const TICK: Duration = Duration::from_millis(250);
const SAVE_EVERY: u32 = 4;
const MAX_IDLE: u32 = 20;
const START_CONNECTIONS: usize = 2;

#[derive(Debug, Clone)]
pub struct Options {
    pub connections: usize,
    pub min_segment: u64,
    pub speed_limit: Option<SpeedLimit>,
    pub max_retries: u32,
    pub headers: HeaderMap,
    pub sha256: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            connections: 8,
            min_segment: 1024 * 1024,
            speed_limit: None,
            max_retries: 8,
            headers: HeaderMap::new(),
            sha256: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub url: String,
    pub dir: PathBuf,
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Probing,
    Downloading,
    Verifying,
    Done,
    Paused,
    Failed,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub phase: Phase,
    pub file_name: Option<String>,
    pub total: Option<u64>,
    pub downloaded: u64,
    pub speed: f64,
    pub connections: usize,
    pub limit: usize,
    pub max_connections: usize,
    pub throttles: u64,
    pub resumable: bool,
    pub resumed: bool,
    pub segments: Vec<[u64; 3]>,
}

impl Progress {
    fn new() -> Self {
        Self {
            phase: Phase::Probing,
            file_name: None,
            total: None,
            downloaded: 0,
            speed: 0.0,
            connections: 0,
            limit: 0,
            max_connections: 0,
            throttles: 0,
            resumable: false,
            resumed: false,
            segments: Vec::new(),
        }
    }
}

#[derive(Clone)]
pub struct Engine {
    client: Client,
}

impl Engine {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .user_agent(concat!("splitload/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .pool_max_idle_per_host(32)
            .build()?;
        Ok(Self { client })
    }

    pub fn start(&self, job: Job, opts: Options) -> Handle {
        let (tx, rx) = watch::channel(Progress::new());
        let cancel = CancellationToken::new();
        let task = tokio::spawn(run(self.client.clone(), job, opts, cancel.clone(), tx));
        Handle {
            progress: rx,
            cancel,
            task,
        }
    }
}

pub struct Handle {
    pub progress: watch::Receiver<Progress>,
    cancel: CancellationToken,
    task: JoinHandle<Result<PathBuf>>,
}

impl Handle {
    pub fn pause(&self) {
        self.cancel.cancel();
    }

    pub fn pauser(&self) -> CancellationToken {
        self.cancel.clone()
    }

    pub async fn wait(self) -> Result<PathBuf> {
        self.task.await.map_err(std::io::Error::other)?
    }
}

async fn run(
    client: Client,
    job: Job,
    opts: Options,
    cancel: CancellationToken,
    tx: watch::Sender<Progress>,
) -> Result<PathBuf> {
    let out = download(client, job, opts, cancel, &tx).await;
    tx.send_modify(|p| {
        p.phase = match &out {
            Ok(_) => Phase::Done,
            Err(EngineError::Cancelled) => Phase::Paused,
            Err(_) => Phase::Failed,
        };
        p.speed = 0.0;
        p.connections = 0;
    });
    out
}

async fn download(
    client: Client,
    job: Job,
    opts: Options,
    cancel: CancellationToken,
    tx: &watch::Sender<Progress>,
) -> Result<PathBuf> {
    let url = Url::parse(&job.url).map_err(|e| EngineError::Url(e.to_string()))?;
    let info = probe_with_retry(&client, &url, &opts, &cancel).await?;

    let name = naming::sanitize(
        job.file_name
            .as_deref()
            .or(info.filename.as_deref())
            .unwrap_or("download"),
    );
    tokio::fs::create_dir_all(&job.dir).await?;
    let part = job.dir.join(format!("{name}.splitload-part"));
    let jpath = Journal::path_for(&part);

    let mut journal = Journal::new(
        url.to_string(),
        info.size,
        info.validator.clone(),
        info.ranged,
    );
    let resumed = match Journal::load(&jpath).await {
        Some(old) if old.matches(&journal) && part.exists() => {
            journal.segments = old.segments;
            true
        }
        _ => false,
    };

    let plan = match (resumed, info.size) {
        (true, _) => Plan::from_triples(&journal.segments),
        (false, Some(size)) if info.ranged => {
            let parts = (size / opts.min_segment.max(1))
                .clamp(1, opts.connections.clamp(1, START_CONNECTIONS) as u64);
            Plan::split(size, parts as usize)
        }
        (false, Some(size)) => Plan::split(size, 1),
        (false, None) => Plan::streaming(),
    };

    let storage = Storage::open(&part, info.size, !resumed)?;
    let work = cancel.child_token();
    let ctx = Arc::new(Ctx {
        client,
        url,
        headers: opts.headers.clone(),
        ranged: info.ranged,
        sized: info.size.is_some(),
        validator: info.validator.clone(),
        plan: Mutex::new(plan),
        storage: storage.clone(),
        limiter: opts.speed_limit.clone(),
        cancel: work.clone(),
        active: AtomicUsize::new(0),
        limit: AtomicUsize::new(if info.ranged {
            opts.connections.clamp(1, START_CONNECTIONS)
        } else {
            1
        }),
        throttles: AtomicU64::new(0),
        min_steal: opts.min_segment.max(64 * 1024),
        max_retries: opts.max_retries,
    });

    let workers = if info.ranged {
        opts.connections.max(1)
    } else {
        1
    };
    tx.send_modify(|p| {
        p.phase = Phase::Downloading;
        p.file_name = Some(name.clone());
        p.total = info.size;
        p.resumable = info.ranged;
        p.max_connections = workers;
        p.resumed = resumed;
    });

    let stop = CancellationToken::new();
    let reporter = tokio::spawn(report(
        ctx.clone(),
        tx.clone(),
        journal.clone(),
        jpath.clone(),
        stop.clone(),
    ));

    let result = supervise(&ctx, workers, &cancel, &work).await;

    stop.cancel();
    let _ = reporter.await;

    if let Err(e) = result {
        if info.ranged {
            let _ = checkpoint(&ctx, &journal, &jpath).await;
        }
        return Err(e);
    }

    storage.sync().await?;
    drop(storage);
    drop(ctx);

    // windowsta handle acıkken rename patlar, ctx dusmeden rename yapma
    let final_path = naming::unique_path(&job.dir, &name);
    tokio::fs::rename(&part, &final_path).await?;
    let _ = tokio::fs::remove_file(&jpath).await;

    if let Some(expected) = opts.sha256 {
        tx.send_modify(|p| p.phase = Phase::Verifying);
        let actual = sha256_file(&final_path).await?;
        if !actual.eq_ignore_ascii_case(expected.trim()) {
            return Err(EngineError::Checksum { expected, actual });
        }
    }
    Ok(final_path)
}

async fn probe_with_retry(
    client: &Client,
    url: &Url,
    opts: &Options,
    cancel: &CancellationToken,
) -> Result<probe::RemoteInfo> {
    let mut attempt = 0u32;
    loop {
        let res = tokio::select! {
            _ = cancel.cancelled() => return Err(EngineError::Cancelled),
            r = probe::probe(client, url, &opts.headers) => r,
        };
        match res {
            Err(e) if e.is_retryable() && attempt < opts.max_retries.min(5) => {
                attempt += 1;
                let wait = e
                    .retry_after()
                    .unwrap_or(Duration::from_secs(1 << attempt.min(4)));
                tokio::select! {
                    _ = cancel.cancelled() => return Err(EngineError::Cancelled),
                    _ = tokio::time::sleep(wait) => {}
                }
            }
            other => return other,
        }
    }
}

async fn supervise(
    ctx: &Arc<Ctx>,
    max: usize,
    cancel: &CancellationToken,
    work: &CancellationToken,
) -> Result<()> {
    let mut set = JoinSet::new();
    let mut ramp = Ramp::new(max, Instant::now(), ctx.plan.lock().unwrap().downloaded());
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut seen_throttles = 0u64;
    let mut idle = (0u32, 0u64);

    loop {
        if cancel.is_cancelled() {
            while set.join_next().await.is_some() {}
            return Err(EngineError::Cancelled);
        }

        let limit = ctx.limit.load(Ordering::SeqCst).clamp(1, max);
        while set.len() < limit {
            let claimed = ctx.plan.lock().unwrap().claim(ctx.min_steal);
            let Some(idx) = claimed else { break };
            set.spawn(worker::run(ctx.clone(), idx));
        }

        if set.is_empty() {
            let (done, downloaded) = {
                let plan = ctx.plan.lock().unwrap();
                (plan.done(), plan.downloaded())
            };
            if done {
                return Ok(());
            }
            if downloaded > idle.1 {
                idle = (0, downloaded);
            }
            idle.0 += 1;
            if idle.0 > MAX_IDLE {
                return Err(EngineError::Stalled);
            }
            ctx.plan.lock().unwrap().release_all();
            let wait = Duration::from_secs(2u64.saturating_mul(idle.0 as u64).min(30));
            tokio::select! {
                _ = cancel.cancelled() => {}
                _ = tokio::time::sleep(wait) => {}
            }
            continue;
        }

        tokio::select! {
            Some(joined) = set.join_next() => {
                let res = joined.map_err(|e| EngineError::Io(std::io::Error::other(e))).and_then(|r| r);
                if let Err(e) = res
                    && !matches!(e, EngineError::Cancelled)
                {
                    work.cancel();
                    while set.join_next().await.is_some() {}
                    return Err(e);
                }
            }
            _ = tick.tick() => {
                let t = ctx.throttles.load(Ordering::SeqCst);
                let throttled = t != seen_throttles;
                seen_throttles = t;
                let downloaded = ctx.plan.lock().unwrap().downloaded();
                let current = ctx.limit.load(Ordering::SeqCst).clamp(1, max);
                let next = ramp.step(Instant::now(), downloaded, current, set.len(), throttled);
                if next != current {
                    ctx.limit.store(next, Ordering::SeqCst);
                }
            }
        }
    }
}

async fn report(
    ctx: Arc<Ctx>,
    tx: watch::Sender<Progress>,
    journal: Journal,
    jpath: PathBuf,
    stop: CancellationToken,
) {
    let mut last = (Instant::now(), ctx.plan.lock().unwrap().downloaded());
    let mut speed = 0.0f64;
    let mut ticks = 0u32;
    let mut interval = tokio::time::interval(TICK);
    loop {
        tokio::select! {
            _ = stop.cancelled() => return,
            _ = interval.tick() => {}
        }
        let (downloaded, segments) = {
            let plan = ctx.plan.lock().unwrap();
            (plan.downloaded(), plan.triples())
        };
        let now = Instant::now();
        let dt = now.duration_since(last.0).as_secs_f64().max(1e-3);
        let inst = downloaded.saturating_sub(last.1) as f64 / dt;
        speed = if speed == 0.0 {
            inst
        } else {
            speed * 0.7 + inst * 0.3
        };
        last = (now, downloaded);

        tx.send_modify(|p| {
            p.downloaded = downloaded;
            p.speed = speed;
            p.connections = ctx.active.load(Ordering::SeqCst);
            p.limit = ctx.limit.load(Ordering::SeqCst);
            p.throttles = ctx.throttles.load(Ordering::SeqCst);
            p.segments = segments;
        });

        ticks += 1;
        if ctx.ranged && ticks.is_multiple_of(SAVE_EVERY) {
            let _ = checkpoint(&ctx, &journal, &jpath).await;
        }
    }
}

async fn checkpoint(ctx: &Ctx, base: &Journal, jpath: &Path) -> Result<()> {
    // sira onemli: once snapshot, sonra fsync, sonra journal. tersi olursa diskte olmayan veriyi var sanarız
    let segments = ctx.plan.lock().unwrap().triples();
    ctx.storage.sync().await?;
    let mut j = base.clone();
    j.segments = segments;
    j.save(jpath).await
}

async fn sha256_file(path: &Path) -> Result<String> {
    let path = path.to_path_buf();
    let digest = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<u8>> {
        use std::io::Read;
        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hasher.finalize().to_vec())
    })
    .await
    .map_err(std::io::Error::other)??;
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}
