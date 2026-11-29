mod support;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use splitload_engine::{Engine, EngineError, Job, Options, Result};
use support::{Rules, spawn};

const MB: usize = 1024 * 1024;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("splitload-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

async fn fetch(url: &str, dir: PathBuf, opts: Options) -> Result<PathBuf> {
    let job = Job {
        url: url.to_string(),
        dir,
        file_name: None,
    };
    Engine::new()?.start(job, opts).wait().await
}

fn conns(n: usize) -> Options {
    Options {
        connections: n,
        min_segment: 256 * 1024,
        ..Options::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn parallel_beats_single_connection() {
    let srv = spawn(
        24 * MB,
        Rules {
            ranges: true,
            max_conns: 64,
            per_conn_bps: 4 * MB as u64,
        },
    )
    .await;

    let t = Instant::now();
    let one = fetch(&srv.url, scratch("single"), conns(1)).await.unwrap();
    let single = t.elapsed();

    let t = Instant::now();
    let many = fetch(&srv.url, scratch("multi"), conns(8)).await.unwrap();
    let multi = t.elapsed();

    eprintln!("single {single:?}  multi {multi:?}");
    assert_eq!(std::fs::read(one).unwrap(), *srv.data);
    assert_eq!(std::fs::read(&many).unwrap(), *srv.data);
    assert_eq!(many.file_name().unwrap(), "test file.bin");
    assert!(
        multi < single.mul_f64(0.6),
        "multi {multi:?} vs single {single:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn survives_connection_limit() {
    let srv = spawn(
        16 * MB,
        Rules {
            ranges: true,
            max_conns: 2,
            per_conn_bps: 8 * MB as u64,
        },
    )
    .await;

    let t = Instant::now();
    let path = fetch(&srv.url, scratch("limit"), conns(8)).await.unwrap();
    let took = t.elapsed();

    eprintln!(
        "limited {took:?}, refused {}",
        srv.refused.load(Ordering::SeqCst)
    );
    assert_eq!(std::fs::read(path).unwrap(), *srv.data);
    assert!(took < Duration::from_secs(4), "took {took:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn works_without_range_support() {
    let srv = spawn(
        3 * MB,
        Rules {
            ranges: false,
            max_conns: 64,
            per_conn_bps: 64 * MB as u64,
        },
    )
    .await;
    let path = fetch(&srv.url, scratch("norange"), conns(8)).await.unwrap();
    assert_eq!(std::fs::read(path).unwrap(), *srv.data);
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_then_resume_keeps_bytes() {
    let srv = spawn(
        8 * MB,
        Rules {
            ranges: true,
            max_conns: 64,
            per_conn_bps: 2 * MB as u64,
        },
    )
    .await;
    let dir = scratch("resume");
    let engine = Engine::new().unwrap();
    let job = Job {
        url: srv.url.clone(),
        dir: dir.clone(),
        file_name: None,
    };

    let handle = engine.start(job.clone(), conns(2));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    handle.pause();
    assert!(matches!(handle.wait().await, Err(EngineError::Cancelled)));
    assert!(dir.join("test file.bin.splitload-part.json").exists());

    let handle = engine.start(job, conns(4));
    let progress = handle.progress.clone();
    let path = handle.wait().await.unwrap();
    assert!(progress.borrow().resumed);
    assert_eq!(std::fs::read(path).unwrap(), *srv.data);
    assert!(!dir.join("test file.bin.splitload-part.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn rejects_bad_checksum() {
    let srv = spawn(
        MB,
        Rules {
            ranges: true,
            max_conns: 64,
            per_conn_bps: 64 * MB as u64,
        },
    )
    .await;
    let opts = Options {
        sha256: Some("00".repeat(32)),
        ..conns(4)
    };
    let err = fetch(&srv.url, scratch("sha"), opts).await.unwrap_err();
    assert!(matches!(err, EngineError::Checksum { .. }));
}
