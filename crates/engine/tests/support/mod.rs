use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Clone, Copy)]
pub struct Rules {
    pub ranges: bool,
    pub max_conns: usize,
    pub per_conn_bps: u64,
}

pub struct Server {
    pub url: String,
    pub data: Arc<Vec<u8>>,
    pub refused: Arc<AtomicUsize>,
}

pub fn payload(len: usize) -> Vec<u8> {
    (0..len)
        .map(|i| (i.wrapping_mul(31) ^ (i >> 9)) as u8)
        .collect()
}

pub async fn spawn(len: usize, rules: Rules) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let data = Arc::new(payload(len));
    let active = Arc::new(AtomicUsize::new(0));
    let refused = Arc::new(AtomicUsize::new(0));

    let (d, a, r) = (data.clone(), active.clone(), refused.clone());
    tokio::spawn(async move {
        while let Ok((sock, _)) = listener.accept().await {
            tokio::spawn(handle(sock, d.clone(), rules, a.clone(), r.clone()));
        }
    });

    Server {
        url: format!("http://{addr}/files/test%20file.bin"),
        data,
        refused,
    }
}

async fn handle(
    mut sock: TcpStream,
    data: Arc<Vec<u8>>,
    rules: Rules,
    active: Arc<AtomicUsize>,
    refused: Arc<AtomicUsize>,
) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 2048];
    loop {
        let Ok(n) = sock.read(&mut tmp).await else {
            return;
        };
        if n == 0 {
            return;
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }

    let req = String::from_utf8_lossy(&buf).to_ascii_lowercase();
    let last = data.len() - 1;
    let range = req
        .lines()
        .find_map(|l| l.strip_prefix("range: bytes="))
        .and_then(|r| {
            let (a, b) = r.trim().split_once('-')?;
            let b = if b.is_empty() { last } else { b.parse().ok()? };
            Some((a.parse::<usize>().ok()?, b))
        });

    if active.fetch_add(1, Ordering::SeqCst) + 1 > rules.max_conns {
        refused.fetch_add(1, Ordering::SeqCst);
        let _ = sock
            .write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .await;
        active.fetch_sub(1, Ordering::SeqCst);
        return;
    }

    let (status, start, end) = match (rules.ranges, range) {
        (true, Some((a, b))) => ("206 Partial Content", a, b.min(last)),
        _ => ("200 OK", 0, last),
    };
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nETag: \"v1\"\r\nConnection: close\r\n",
        end - start + 1
    );
    if rules.ranges {
        head.push_str("Accept-Ranges: bytes\r\n");
        if status.starts_with("206") {
            head.push_str(&format!(
                "Content-Range: bytes {start}-{end}/{}\r\n",
                data.len()
            ));
        }
    }
    head.push_str("\r\n");

    if sock.write_all(head.as_bytes()).await.is_ok() {
        let began = Instant::now();
        let mut sent = 0u64;
        for chunk in data[start..=end].chunks(64 * 1024) {
            if sock.write_all(chunk).await.is_err() {
                break;
            }
            sent += chunk.len() as u64;
            let due = Duration::from_secs_f64(sent as f64 / rules.per_conn_bps as f64);
            if let Some(wait) = due.checked_sub(began.elapsed()) {
                tokio::time::sleep(wait).await;
            }
        }
    }
    active.fetch_sub(1, Ordering::SeqCst);
}
