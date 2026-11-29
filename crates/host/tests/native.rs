use std::process::Stdio;
use std::time::Duration;

use serde_json::json;
use splitload_bridge::{Request, Response, serve_at};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command;

fn endpoint(tag: &str) -> String {
    #[cfg(windows)]
    return format!(r"\\.\pipe\splitload-host-test-{tag}-{}", std::process::id());
    #[cfg(unix)]
    return format!(
        "{}/splitload-host-test-{tag}-{}.sock",
        std::env::temp_dir().display(),
        std::process::id()
    );
}

async fn run_host(endpoint: &str, msg: &serde_json::Value) -> Response {
    let mut child = Command::new(env!("CARGO_BIN_EXE_splitload-host"))
        .env("SPLITLOAD_BRIDGE_ENDPOINT", endpoint)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let body = serde_json::to_vec(msg).unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin
        .write_all(&(body.len() as u32).to_le_bytes())
        .await
        .unwrap();
    stdin.write_all(&body).await.unwrap();
    drop(stdin);

    let mut out = Vec::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_end(&mut out)
        .await
        .unwrap();
    child.wait().await.unwrap();
    let n = u32::from_le_bytes(out[..4].try_into().unwrap()) as usize;
    serde_json::from_slice(&out[4..4 + n]).unwrap()
}

#[tokio::test]
async fn forwards_add_like_chrome_would() {
    let ep = endpoint("add");
    let server = ep.clone();
    tokio::spawn(async move {
        serve_at(&server, |req| async move {
            match req {
                Request::Add { urls, cookies, .. } if cookies.as_deref() == Some("sid=1") => {
                    Response::ok(urls.len())
                }
                _ => Response::err("unexpected"),
            }
        })
        .await
    });
    tokio::time::sleep(Duration::from_millis(100)).await;

    let msg = json!({
        "type": "add",
        "urls": ["https://a.test/f.iso"],
        "cookies": "sid=1",
        "userAgent": "ua"
    });
    assert_eq!(run_host(&ep, &msg).await, Response::ok(1));
}

#[tokio::test]
async fn ping_reports_app_not_running() {
    let resp = run_host(&endpoint("none"), &json!({ "type": "ping" })).await;
    assert!(!resp.ok);
    assert_eq!(resp.error.as_deref(), Some("app not running"));
}

#[tokio::test]
async fn rejects_unknown_message() {
    let resp = run_host(&endpoint("bad"), &json!({ "type": "formatDisk" })).await;
    assert!(!resp.ok);
    assert!(resp.error.unwrap().starts_with("bad message"));
}
