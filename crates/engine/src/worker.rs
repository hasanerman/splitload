use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::{self, HeaderMap};
use reqwest::{Client, StatusCode, Url};
use tokio_util::sync::CancellationToken;

use crate::error::{EngineError, Result};
use crate::limiter::SpeedLimit;
use crate::plan::Plan;
use crate::probe;
use crate::storage::Storage;

const FLUSH_AT: usize = 512 * 1024;

pub(crate) struct Ctx {
    pub client: Client,
    pub url: Url,
    pub headers: HeaderMap,
    pub ranged: bool,
    pub sized: bool,
    pub validator: Option<String>,
    pub plan: Mutex<Plan>,
    pub storage: Storage,
    pub limiter: Option<SpeedLimit>,
    pub cancel: CancellationToken,
    pub active: AtomicUsize,
    pub limit: AtomicUsize,
    pub throttles: AtomicU64,
    pub min_steal: u64,
    pub max_retries: u32,
}

impl Ctx {
    fn pos(&self, idx: usize) -> u64 {
        self.plan.lock().unwrap().slots[idx].pos
    }

    fn release(&self, idx: usize) {
        self.plan.lock().unwrap().release(idx);
    }
}

#[derive(PartialEq, Eq)]
enum Flow {
    Go,
    Stop,
}

pub(crate) async fn run(ctx: Arc<Ctx>, idx: usize) -> Result<()> {
    ctx.active.fetch_add(1, Ordering::SeqCst);
    let out = drive(&ctx, idx).await;
    ctx.active.fetch_sub(1, Ordering::SeqCst);
    out
}

async fn drive(ctx: &Ctx, mut idx: usize) -> Result<()> {
    loop {
        let mut failures = 0u32;
        loop {
            let before = ctx.pos(idx);
            let Err(e) = fetch(ctx, idx).await else { break };
            if ctx.cancel.is_cancelled() {
                ctx.release(idx);
                return Err(EngineError::Cancelled);
            }
            if ctx.pos(idx) > before {
                failures = 0;
            }
            // sunucu 429 atıyosa baglantı sayısını dusur, tcp gibi aimd
            if e.is_throttle() {
                ctx.throttles.fetch_add(1, Ordering::SeqCst);
                let active = ctx.active.load(Ordering::SeqCst);
                ctx.limit
                    .fetch_min(active.saturating_sub(1).max(1), Ordering::SeqCst);
                if active > 1 {
                    ctx.release(idx);
                    return Ok(());
                }
            }
            failures += 1;
            if !e.is_retryable() || failures > ctx.max_retries {
                ctx.release(idx);
                return Err(e);
            }
            let delay = e.retry_after().unwrap_or_else(|| backoff(failures));
            tokio::select! {
                _ = ctx.cancel.cancelled() => {
                    ctx.release(idx);
                    return Err(EngineError::Cancelled);
                }
                _ = tokio::time::sleep(delay) => {}
            }
        }

        let over = ctx.active.load(Ordering::SeqCst) > ctx.limit.load(Ordering::SeqCst);
        let next = {
            let mut plan = ctx.plan.lock().unwrap();
            plan.release(idx);
            if over {
                return Ok(());
            }
            plan.claim(ctx.min_steal)
        };
        match next {
            Some(i) => idx = i,
            None => return Ok(()),
        }
    }
}

fn backoff(attempt: u32) -> Duration {
    let base = 500u64.saturating_mul(1 << attempt.min(6)).min(30_000);
    let jitter = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 % 300)
        .unwrap_or(0);
    Duration::from_millis(base + jitter)
}

async fn fetch(ctx: &Ctx, idx: usize) -> Result<()> {
    let (pos, end) = {
        let mut plan = ctx.plan.lock().unwrap();
        let s = &mut plan.slots[idx];
        // range yoksa devam edemeyiz bastan basla
        if !ctx.ranged {
            s.pos = s.start;
        }
        (s.pos, s.end)
    };
    if pos >= end {
        return Ok(());
    }

    let mut req = ctx
        .client
        .get(ctx.url.clone())
        .headers(ctx.headers.clone())
        .header(header::ACCEPT_ENCODING, "identity");
    if ctx.ranged {
        req = req.header(header::RANGE, format!("bytes={}-{}", pos, end - 1));
        if let Some(v) = ctx.validator.as_deref().and_then(probe::if_range) {
            req = req.header(header::IF_RANGE, v);
        }
    }

    let resp = tokio::select! {
        _ = ctx.cancel.cancelled() => return Err(EngineError::Cancelled),
        r = req.send() => r?,
    };
    let resp = probe::check_status(resp)?;

    if ctx.ranged {
        if resp.status() != StatusCode::PARTIAL_CONTENT {
            return Err(EngineError::RemoteChanged);
        }
        let start = resp
            .headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(probe::parse_content_range)
            .map(|r| r.0);
        if start != Some(pos) {
            return Err(EngineError::BadRange);
        }
    }

    let mut stream = resp.bytes_stream();
    let mut buf = Vec::with_capacity(FLUSH_AT);
    let mut cursor = pos;

    loop {
        let next = tokio::select! {
            _ = ctx.cancel.cancelled() => {
                let _ = flush(ctx, idx, &mut cursor, &mut buf).await;
                return Err(EngineError::Cancelled);
            }
            n = stream.next() => n,
        };
        match next {
            Some(Ok(chunk)) => {
                if let Some(l) = &ctx.limiter {
                    l.take(chunk.len()).await;
                }
                buf.extend_from_slice(&chunk);
                if buf.len() >= FLUSH_AT
                    && flush(ctx, idx, &mut cursor, &mut buf).await? == Flow::Stop
                {
                    return Ok(());
                }
            }
            Some(Err(e)) => {
                flush(ctx, idx, &mut cursor, &mut buf).await?;
                return Err(e.into());
            }
            None => {
                let flow = flush(ctx, idx, &mut cursor, &mut buf).await?;
                let mut plan = ctx.plan.lock().unwrap();
                let s = &mut plan.slots[idx];
                if !ctx.sized {
                    s.end = s.pos;
                    return Ok(());
                }
                return if flow == Flow::Stop || s.done() {
                    Ok(())
                } else {
                    Err(EngineError::Truncated)
                };
            }
        }
    }
}

async fn flush(ctx: &Ctx, idx: usize, cursor: &mut u64, buf: &mut Vec<u8>) -> Result<Flow> {
    if buf.is_empty() {
        return Ok(Flow::Go);
    }
    let end = ctx.plan.lock().unwrap().slots[idx].end;
    let allowed = end.saturating_sub(*cursor).min(buf.len() as u64) as usize;
    let mut data = std::mem::replace(buf, Vec::with_capacity(FLUSH_AT));
    let whole = allowed == data.len();

    // baska worker yarisini caldıysa end kuculmus olabilir, fazlasini yazma
    if allowed > 0 {
        data.truncate(allowed);
        ctx.storage.write_at(*cursor, data).await?;
        *cursor += allowed as u64;
    }

    let mut plan = ctx.plan.lock().unwrap();
    let s = &mut plan.slots[idx];
    s.pos = s.pos.max(*cursor);
    Ok(if !whole || *cursor >= s.end {
        Flow::Stop
    } else {
        Flow::Go
    })
}
